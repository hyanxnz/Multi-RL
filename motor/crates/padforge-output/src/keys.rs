//! Keyboard and mouse, sent by a thread of its own. Everything held is released on each
//! interruption, and nothing is sent while the program of the user in front is this one.
use crate::{Refused, SLOTS};
use padforge_types::{Desk, Keys, Stick};
use serde::Serialize;
use std::{
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    thread,
    time::{Duration, Instant},
};

/// The keyboard and mouse of the system. Lives on one thread.
pub trait Hands: 'static {
    /// Presses or releases everything in the list. It may be done in part when refused.
    fn press(&mut self, keys: Keys, down: bool) -> Result<(), Refused>;
    fn move_by(&mut self, x: i32, y: i32) -> Result<(), Refused>;
    /// Whether whoever is in front may receive it.
    fn allowed(&mut self) -> bool;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct KeysStatus {
    pub on: bool,
    /// Why it is off, when nobody asked for it.
    pub fault: Option<&'static str>,
    /// Which pad feeds it.
    pub slot: Option<usize>,
}

/// Without news from the reader for this long, everything is released.
const SILENCE: Duration = Duration::from_millis(500);
/// How long the pointer goes between two moves.
const TICK: Duration = Duration::from_millis(4);
/// How long the end waits for Windows to take the releases.
const RELEASE: Duration = Duration::from_millis(1000);
const CLOSE: Duration = Duration::from_millis(2000);

#[derive(Default)]
struct Mail {
    status: KeysStatus,
    /// `None` without a pad, or paused.
    desk: Option<Desk>,
    news: Option<Instant>,
    stop: bool,
    running: bool,
}
#[derive(Default)]
struct Shared {
    mail: Mutex<Mail>,
    wake: Condvar,
    /// The user paused the output.
    quiet: AtomicBool,
}
impl Shared {
    fn lock(&self) -> MutexGuard<'_, Mail> {
        self.mail.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Kept by whoever turns the keyboard and mouse on and off.
#[derive(Clone, Default)]
pub struct KeyPort(Arc<Shared>);
impl KeyPort {
    pub fn feed(&self) -> KeyFeed {
        KeyFeed(self.0.clone())
    }
    /// Fed by one slot. `create` runs on the new thread.
    pub fn open<H: Hands>(
        &self,
        slot: usize,
        create: impl FnOnce() -> H + Send + 'static,
    ) -> Result<(), &'static str> {
        if slot >= SLOTS {
            return Err("invalid_slot");
        }
        let mut mail = self.0.lock();
        if mail.running {
            return Err("output_busy");
        }
        *mail = Mail {
            status: KeysStatus {
                on: true,
                fault: None,
                slot: Some(slot),
            },
            running: true,
            ..Default::default()
        };
        drop(mail);
        let running = Running(self.0.clone());
        thread::Builder::new()
            .name("padforge-keys".into())
            .spawn(move || {
                let mut held = Held {
                    hands: create(),
                    down: Keys::default(),
                    rest: Stick::default(),
                };
                serve(&running.0, &mut held);
                let released = held.release();
                drop(held);
                if !released {
                    running.0.lock().status.fault = Some("keys_stuck");
                }
            })
            .map(|_| ())
            .map_err(|_| "thread_failed")
    }
    /// Releases everything. False if the system did not answer in time.
    pub fn close(&self) -> bool {
        let mut mail = self.0.lock();
        mail.stop = true;
        self.0.wake.notify_all();
        let (mail, _) = self
            .0
            .wake
            .wait_timeout_while(mail, CLOSE, |mail| mail.running)
            .unwrap_or_else(PoisonError::into_inner);
        !mail.running
    }
    pub fn status(&self) -> KeysStatus {
        self.0.lock().status
    }
    /// Releases everything while the output is paused.
    pub fn set_quiet(&self, on: bool) {
        self.0.quiet.store(on, SeqCst);
        self.0.wake.notify_all();
    }
}
struct Running(Arc<Shared>);
impl Drop for Running {
    fn drop(&mut self) {
        let mut mail = self.0.lock();
        if thread::panicking() {
            mail.status.fault = Some("thread_failed");
        }
        mail.status.on = false;
        mail.status.slot = None;
        mail.running = false;
        self.0.wake.notify_all();
    }
}

/// The side of the reader.
pub struct KeyFeed(Arc<Shared>);
impl KeyFeed {
    /// The whole state wanted now, once per reading. `None` releases everything.
    pub fn send(&mut self, slot: usize, desk: Option<Desk>) {
        let mut mail = self.0.lock();
        if mail.running && mail.status.slot == Some(slot) {
            let changed = mail.desk != desk;
            mail.desk = desk;
            mail.news = Some(Instant::now());
            if changed {
                self.0.wake.notify_all();
            }
        }
    }
}
impl Drop for KeyFeed {
    fn drop(&mut self) {
        // The reader ended, so nobody else could say when to release.
        self.0.lock().stop = true;
        self.0.wake.notify_all();
    }
}

/// Releases what it pressed, even after a panic.
struct Held<H: Hands> {
    hands: H,
    down: Keys,
    /// Parts of a pixel still to move.
    rest: Stick<f32>,
}
impl<H: Hands> Held<H> {
    /// Tried again in the next round when refused, as during a lock screen.
    fn turn(&mut self, wanted: Desk, elapsed: Duration) {
        let (mut up, mut new) = (self.down, wanted.keys);
        for key in wanted.keys.iter() {
            up.set(key, false);
        }
        for key in self.down.iter() {
            new.set(key, false);
        }
        // Releases first, so that a change of layer never holds both.
        if !up.is_empty() && self.hands.press(up, false).is_ok() {
            for key in up.iter() {
                self.down.set(key, false);
            }
        }
        if !new.is_empty() {
            // A refused press may still have arrived in part, so it is released later.
            for key in new.iter() {
                self.down.set(key, true);
            }
            if self.hands.press(new, true).is_err() && self.hands.press(new, false).is_ok() {
                for key in new.iter() {
                    self.down.set(key, false);
                }
            }
        }
        if wanted.pointer == Stick::default() {
            self.rest = Stick::default();
            return;
        }
        let seconds = elapsed.min(SILENCE).as_secs_f32();
        self.rest.x += wanted.pointer.x * seconds;
        self.rest.y += wanted.pointer.y * seconds;
        let (x, y) = (self.rest.x.trunc(), self.rest.y.trunc());
        self.rest.x -= x;
        self.rest.y -= y;
        if x != 0.0 || y != 0.0 {
            // A lost move is not worth repeating.
            let _ = self.hands.move_by(x as i32, y as i32);
        }
    }
    fn release(&mut self) -> bool {
        let start = Instant::now();
        while !self.down.is_empty() {
            if self.hands.press(self.down, false).is_ok() {
                self.down = Keys::default();
            } else if start.elapsed() > RELEASE {
                return false;
            } else {
                thread::sleep(Duration::from_millis(20));
            }
        }
        true
    }
}
impl<H: Hands> Drop for Held<H> {
    fn drop(&mut self) {
        if !self.down.is_empty() {
            let _ = self.hands.press(self.down, false);
        }
    }
}

fn serve<H: Hands>(shared: &Shared, held: &mut Held<H>) {
    let mut last = Instant::now();
    loop {
        let wanted = {
            let mail = shared.lock();
            if mail.stop {
                return;
            }
            let recent = mail.news.is_some_and(|at| at.elapsed() < SILENCE);
            mail.desk.filter(|_| recent)
        };
        let wanted = wanted.filter(|_| !shared.quiet.load(SeqCst) && held.hands.allowed());
        let wanted = wanted.unwrap_or_default();
        let now = Instant::now();
        held.turn(wanted, now - last);
        last = now;
        if wanted.pointer != Stick::default() {
            // More precise than the wait below, which follows the system tick.
            thread::sleep(TICK);
            continue;
        }
        let mail = shared.lock();
        let same = |mail: &mut Mail| {
            !mail.stop && mail.desk.unwrap_or_default() == wanted && !shared.quiet.load(SeqCst)
        };
        // Also looks from time to time at who is in front and at the silence.
        drop(shared.wake.wait_timeout_while(mail, 4 * TICK, same));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use padforge_types::Key;
    use std::sync::mpsc::{Receiver, Sender, channel};

    #[derive(Clone, Debug, PartialEq)]
    enum Event {
        Down(Vec<&'static str>),
        Up(Vec<&'static str>),
        Move(i32, i32),
    }
    #[derive(Clone)]
    struct Steer(Arc<(AtomicBool, AtomicBool)>);
    struct Fake(Sender<Event>, Steer);
    impl Hands for Fake {
        fn press(&mut self, keys: Keys, down: bool) -> Result<(), Refused> {
            if self.1.0.1.load(SeqCst) {
                return Err(Refused);
            }
            let names = keys.iter().map(Key::name).collect();
            let event = if down { Event::Down } else { Event::Up };
            self.0.send(event(names)).unwrap();
            Ok(())
        }
        fn move_by(&mut self, x: i32, y: i32) -> Result<(), Refused> {
            assert!(x != 0 || y != 0);
            self.0.send(Event::Move(x, y)).unwrap();
            Ok(())
        }
        fn allowed(&mut self) -> bool {
            !self.1.0.0.load(SeqCst)
        }
    }
    fn wanted(names: &[&str]) -> Option<Desk> {
        let mut desk = Desk::default();
        for name in names {
            desk.keys.set(Key::named(name).unwrap(), true);
        }
        Some(desk)
    }
    fn start() -> (KeyPort, KeyFeed, Receiver<Event>, Steer) {
        let port = KeyPort::default();
        let feed = port.feed();
        let steer = Steer(Arc::default());
        let (log, events) = channel();
        let other = steer.clone();
        port.open(2, move || Fake(log, other)).unwrap();
        (port, feed, events, steer)
    }
    /// Reads go on for a while, as with a real pad.
    fn hold(feed: &mut KeyFeed, ms: u64, desk: Option<Desk>) {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            feed.send(2, desk);
            thread::sleep(Duration::from_millis(4));
        }
    }
    use Event::*;

    #[test]
    fn keys_go_down_once_and_up_on_every_interruption() {
        let (port, mut feed, events, steer) = start();
        let next = || events.try_iter().collect::<Vec<_>>();
        assert_eq!(port.open(0, || unreachable!() as Fake), Err("output_busy"));
        feed.send(0, wanted(&["a"]));
        hold(&mut feed, 80, wanted(&["w", "shift"]));
        assert_eq!(next(), [Down(vec!["w", "shift"])]);
        hold(&mut feed, 80, wanted(&["shift", "mouseLeft"]));
        assert_eq!(next(), [Up(vec!["w"]), Down(vec!["mouseLeft"])]);
        // The pad left.
        hold(&mut feed, 80, None);
        assert_eq!(next(), [Up(vec!["shift", "mouseLeft"])]);
        hold(&mut feed, 80, wanted(&["a"]));
        port.set_quiet(true);
        hold(&mut feed, 80, wanted(&["a"]));
        port.set_quiet(false);
        assert_eq!(next(), [Down(vec!["a"]), Up(vec!["a"])]);
        hold(&mut feed, 80, wanted(&["a"]));
        // This application came to the front.
        steer.0.0.store(true, SeqCst);
        hold(&mut feed, 80, wanted(&["a"]));
        assert_eq!(next(), [Down(vec!["a"]), Up(vec!["a"])]);
        steer.0.0.store(false, SeqCst);
        hold(&mut feed, 80, wanted(&["a"]));
        // The reader is stuck.
        thread::sleep(Duration::from_millis(700));
        assert_eq!(next(), [Down(vec!["a"]), Up(vec!["a"])]);
        hold(&mut feed, 80, wanted(&["a"]));
        assert!(port.close());
        assert_eq!(next(), [Down(vec!["a"]), Up(vec!["a"])]);
        assert_eq!(port.status(), KeysStatus::default());
    }
    #[test]
    fn a_refused_release_is_tried_again_and_reported_if_it_never_works() {
        let (port, mut feed, events, steer) = start();
        hold(&mut feed, 80, wanted(&["a"]));
        steer.0.1.store(true, SeqCst);
        hold(&mut feed, 80, None);
        steer.0.1.store(false, SeqCst);
        hold(&mut feed, 80, None);
        let seen: Vec<_> = events.try_iter().collect();
        assert_eq!(seen, [Down(vec!["a"]), Up(vec!["a"])]);
        // The end of the reader is the end of everything.
        hold(&mut feed, 80, wanted(&["a"]));
        steer.0.1.store(true, SeqCst);
        drop(feed);
        let start = Instant::now();
        while port.status().on {
            assert!(start.elapsed() < CLOSE);
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(port.status().fault, Some("keys_stuck"));
    }
    #[test]
    fn the_pointer_keeps_its_speed_and_stops_at_once() {
        let (port, mut feed, events, _) = start();
        let desk = Desk {
            pointer: Stick {
                // Less than a pixel at a time, so the parts have to add up.
                x: 50.0,
                y: -130.0,
            },
            ..Default::default()
        };
        let begin = Instant::now();
        hold(&mut feed, 400, Some(desk));
        hold(&mut feed, 40, Some(Desk::default()));
        let seconds = begin.elapsed().as_secs_f32();
        let moved = events.try_iter().fold((0, 0), |sum, event| match event {
            Move(x, y) => (sum.0 + x, sum.1 + y),
            other => panic!("{other:?}"),
        });
        // From the shortest to the longest time that it may have been moving.
        assert!(
            (19..=(50. * seconds) as i32 + 1).contains(&moved.0),
            "{moved:?}"
        );
        assert!((moved.0 * 13 / 5 + moved.1).abs() <= 4, "{moved:?}");
        hold(&mut feed, 60, Some(Desk::default()));
        assert_eq!(events.try_iter().count(), 0);
        assert!(port.close());
    }
}
