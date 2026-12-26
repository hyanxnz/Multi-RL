//! One virtual pad, created and fed by a thread of its own. The reader leaves the last state
//! and goes on, so a slow or stuck driver never holds a reading.
use crate::{KeyFeed, KeyPort, Output, Pad, Refused, SLOTS, Seen};
use padforge_types::{Desk, DeviceId, Stick};
use serde::Serialize;
use std::{
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU8, Ordering::SeqCst},
    },
    thread,
    time::{Duration, Instant},
};

/// A virtual pad of the system. Lives and dies on one thread. Dropping it removes the pad.
pub trait Device {
    fn send(&mut self, pad: &Pad) -> Result<(), Refused>;
    /// The vibration the game asks for, heavy and light motor.
    fn motors(&self) -> (u8, u8) {
        (0, 0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Off,
    /// Created, but not yet told apart from the real pads. Carries no input.
    Opening,
    On,
    /// Being released and removed.
    Closing,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Status {
    pub phase: Phase,
    /// Why it is off, when nobody asked for it.
    pub fault: Option<&'static str>,
    /// Which pad feeds it. Unknown until one shows up, when none was chosen.
    pub slot: Option<usize>,
    pub sent: u64,
    /// States replaced by a newer one before the driver took them.
    pub skipped: u64,
    /// The slowest answer of the driver, in microseconds.
    pub worst_us: u64,
    /// How much of the vibration of the game reaches the source pad, in percent.
    pub vibration: u8,
}

/// Makes the source pad vibrate. Lives on a thread of its own, as it may be slow.
pub trait Shake: 'static {
    /// Strong and weak motor. Kept until the next call.
    fn shake(&mut self, slot: usize, motors: (u8, u8)) -> Result<(), Refused>;
}
/// How often the motors are looked at.
const PULSE: Duration = Duration::from_millis(8);

/// Without news from the reader for this long, everything is released.
const SILENCE: Duration = Duration::from_millis(500);
/// After this many silences in a row, the pad is removed.
const SILENCES: u32 = 10;
const IDENTIFY: Duration = Duration::from_secs(3);
/// The system may still show a removed pad for a moment.
const SETTLE: Duration = Duration::from_secs(2);
/// How long the only new pad of the right model has to stay before it is taken for ours.
const TWIN: Duration = Duration::from_secs(1);
const CLOSE: Duration = Duration::from_secs(3);

#[derive(Default)]
struct Mail {
    status: Status,
    pad: Pad,
    fresh: bool,
    /// The reader finished a round since the last look.
    beat: bool,
    stop: bool,
    /// The reader knows that a new pad may be ours.
    armed: bool,
    marker: Option<Pad>,
    found: bool,
    running: bool,
    ended: Option<Instant>,
    /// What the game asks for. Zero without news from the source pad.
    motors: (u8, u8),
}
#[derive(Default)]
struct Shared {
    mail: Mutex<Mail>,
    /// Percent of the vibration. Kept while the application is open.
    vibration: AtomicU8,
    /// The user paused the output.
    quiet: AtomicBool,
    wake: Condvar,
}
impl Shared {
    fn lock(&self) -> MutexGuard<'_, Mail> {
        // Nothing here can be left half done, so a panic elsewhere does not matter.
        self.mail.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Waits until `done`, a request to stop, or the limit. Tells if `done` was reached.
    fn wait(&self, limit: Duration, done: impl Fn(&Mail) -> bool) -> bool {
        let (mail, _) = self
            .wake
            .wait_timeout_while(self.lock(), limit, |mail| !mail.stop && !done(mail))
            .unwrap_or_else(PoisonError::into_inner);
        !mail.stop && done(&mail)
    }
}

/// Kept by whoever turns the virtual pad on and off. The keyboard and mouse have a switch
/// of their own.
#[derive(Clone, Default)]
pub struct Port(Arc<Shared>, KeyPort);
impl Port {
    pub fn keys(&self) -> &KeyPort {
        &self.1
    }
    /// Turns everything off.
    pub fn close_all(&self) -> bool {
        let keys = self.1.close();
        self.close() && keys
    }
    /// What the reader feeds. When it is dropped, the virtual pad is removed.
    pub fn feed(&self) -> Feed {
        Feed {
            shared: self.0.clone(),
            known: [None; SLOTS],
            own: None,
            twin: None,
            keys: self.1.feed(),
        }
    }
    /// Fed by `slot`, or by the first pad that shows up. `create` runs on the new thread.
    /// The result shows up in the status.
    pub fn open<D: Device>(
        &self,
        slot: Option<usize>,
        create: impl FnOnce() -> Result<D, &'static str> + Send + 'static,
    ) -> Result<(), &'static str> {
        self.open_with(slot, create, || None::<Still>)
    }
    /// The same, but the vibration of the game goes back to the source pad. Without a
    /// `shaker` everything else still works.
    pub fn open_with<D: Device, S: Shake>(
        &self,
        slot: Option<usize>,
        create: impl FnOnce() -> Result<D, &'static str> + Send + 'static,
        shaker: impl FnOnce() -> Option<S> + Send + 'static,
    ) -> Result<(), &'static str> {
        if slot.is_some_and(|slot| slot >= SLOTS) {
            return Err("invalid_slot");
        }
        let mut mail = self.0.lock();
        if mail.running {
            return Err("output_busy");
        }
        *mail = Mail {
            status: Status {
                phase: Phase::Opening,
                slot,
                ..Default::default()
            },
            running: true,
            ..Default::default()
        };
        // `Running` needs the lock, also when the thread cannot start.
        drop(mail);
        let running = Running(self.0.clone());
        let started = thread::Builder::new()
            .name("padforge-output".into())
            .spawn(move || {
                let result = serve(&running.0, create, shaker);
                running.0.lock().status.fault = result.err();
            });
        started.map(|_| ()).map_err(|_| "thread_failed")
    }
    /// Releases and removes the pad. False if the driver did not answer in time.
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
    pub fn status(&self) -> Status {
        Status {
            vibration: self.0.vibration.load(SeqCst),
            ..self.0.lock().status
        }
    }
    /// From 0, none, to 100, as strong as the game asks.
    pub fn set_vibration(&self, percent: u8) {
        self.0.vibration.store(percent.min(100), SeqCst);
    }
    pub fn quiet(&self) -> bool {
        self.0.quiet.load(SeqCst)
    }
    /// Stops the motors and releases the keys while the output is paused.
    pub fn set_quiet(&self, on: bool) {
        self.0.quiet.store(on, SeqCst);
        self.1.set_quiet(on);
    }
}

/// Marks the end of the thread, even after a panic.
struct Running(Arc<Shared>);
impl Drop for Running {
    fn drop(&mut self) {
        let mut mail = self.0.lock();
        if thread::panicking() {
            mail.status.fault = Some("thread_failed");
        }
        mail.status.phase = Phase::Off;
        mail.status.slot = None;
        mail.running = false;
        mail.ended = Some(Instant::now());
        self.0.wake.notify_all();
    }
}

/// Small enough to be inside the deadzone of any game, and different every time.
fn marker() -> Pad {
    let mut seed = std::time::UNIX_EPOCH
        .elapsed()
        .map_or(1, |t| t.as_nanos() as u64);
    let mut axis = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let steps = 100 + (seed >> 33) % 500;
        steps as f32 / 32767. * if seed >> 63 == 0 { 1. } else { -1. }
    };
    Pad {
        left: Stick {
            x: axis(),
            y: axis(),
        },
        right: Stick {
            x: axis(),
            y: axis(),
        },
        ..Default::default()
    }
}
/// The drivers keep 16 bits per axis, with one step more on the negative side.
fn same(a: &Pad, b: &Pad) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() < 1.5 / 32767.;
    near(a.left.x, b.left.x)
        && near(a.left.y, b.left.y)
        && near(a.right.x, b.right.x)
        && near(a.right.y, b.right.y)
        && a.buttons == b.buttons
        && near(a.lt, b.lt)
        && near(a.rt, b.rt)
}

/// A pad that never vibrates.
struct Still;
impl Shake for Still {
    fn shake(&mut self, _: usize, _: (u8, u8)) -> Result<(), Refused> {
        Ok(())
    }
}
/// Waits for the motors to stop before the output counts as closed, even after a panic.
struct Shaking(Arc<Shared>, Option<thread::JoinHandle<()>>);
impl Drop for Shaking {
    fn drop(&mut self) {
        self.0.lock().status.phase = Phase::Closing;
        if let Some(thread) = self.1.take() {
            let _ = thread.join();
        }
    }
}
fn shake(shared: &Shared, mut shaker: impl Shake) {
    // `None` when the last command failed, so the motors may be in any state.
    let mut last = Some((0, 0));
    let (mut slot, mut failed) = (None, None::<Instant>);
    loop {
        let (phase, source, asked) = {
            let mail = shared.lock();
            (mail.status.phase, mail.status.slot, mail.motors)
        };
        let percent = match shared.quiet.load(SeqCst) || phase != Phase::On {
            true => 0,
            false => u32::from(shared.vibration.load(SeqCst)),
        };
        let part = |motor: u8| (u32::from(motor) * percent / 100) as u8;
        let next = (part(asked.0), part(asked.1));
        slot = slot.or(source);
        let wait = phase != Phase::Closing && failed.is_some_and(|at| at.elapsed() < SILENCE);
        if let Some(slot) = slot.filter(|_| last != Some(next) && !wait) {
            let done = shaker.shake(slot, next).is_ok();
            last = done.then_some(next);
            failed = (!done).then(Instant::now);
        }
        if phase == Phase::Closing {
            return;
        }
        thread::sleep(PULSE);
    }
}

fn serve<D: Device, S: Shake>(
    shared: &Arc<Shared>,
    create: impl FnOnce() -> Result<D, &'static str>,
    shaker: impl FnOnce() -> Option<S> + Send + 'static,
) -> Result<(), &'static str> {
    // A request to stop is not a fault, unless it came with one.
    let stopped = |fault| {
        let mail = shared.lock();
        match (mail.stop, mail.status.fault) {
            (true, None) => Ok(()),
            (true, Some(fault)) => Err(fault),
            _ => Err(fault),
        }
    };
    if !shared.wait(IDENTIFY, |mail| mail.armed) {
        return stopped("reader_stopped");
    }
    let mut device = create()?;
    let motors = shared.clone();
    // Without this thread the pad still works, only without vibration.
    let thread = thread::Builder::new()
        .name("padforge-motors".into())
        .spawn(move || {
            if let Some(shaker) = shaker() {
                shake(&motors, shaker);
            }
        });
    let shaking = Shaking(shared.clone(), thread.ok());
    let result = feed(shared, &mut device);
    drop(shaking);
    // The driver also forgets everything when the pad is removed. This is the polite way.
    let _ = device.send(&Pad::default());
    drop(device);
    match result {
        Ok(()) => stopped("thread_failed"),
        Err(fault) => stopped(fault),
    }
}
fn feed(shared: &Shared, device: &mut impl Device) -> Result<(), &'static str> {
    let marker = marker();
    let start = Instant::now();
    loop {
        // A pad that was just created may lose the first state.
        device.send(&marker).map_err(|_| "driver_refused")?;
        shared.lock().marker = Some(marker);
        if shared.wait(Duration::from_millis(100), |mail| mail.found) {
            break;
        }
        if shared.lock().stop {
            return Ok(());
        }
        if start.elapsed() > IDENTIFY {
            return Err("not_identified");
        }
    }
    device.send(&Pad::default()).map_err(|_| "driver_refused")?;
    {
        let mut mail = shared.lock();
        mail.status.phase = Phase::On;
        // Whatever came before the pad was ready is old.
        mail.fresh = false;
    }
    let mut silences = 0;
    loop {
        let fresh = shared.wait(SILENCE, |mail| mail.fresh);
        let (pad, beat) = {
            let mut mail = shared.lock();
            if mail.stop {
                return Ok(());
            }
            mail.fresh = false;
            (mail.pad, std::mem::take(&mut mail.beat))
        };
        if !fresh {
            shared.lock().motors = (0, 0);
            if beat {
                silences = 0;
                continue;
            }
            silences += 1;
            if silences == SILENCES {
                return Err("reader_stopped");
            }
        } else {
            silences = 0;
        }
        let pad = if fresh { pad } else { Pad::default() };
        let start = Instant::now();
        device.send(&pad).map_err(|_| "driver_refused")?;
        let took = start.elapsed().as_micros() as u64;
        let motors = device.motors();
        let mut mail = shared.lock();
        mail.motors = if fresh { motors } else { (0, 0) };
        mail.status.sent += 1;
        mail.status.worst_us = mail.status.worst_us.max(took);
    }
}

/// The side of the reader. Also finds which input is the virtual pad and keeps it out.
pub struct Feed {
    shared: Arc<Shared>,
    /// Pads that were here before ours.
    known: [Option<DeviceId>; SLOTS],
    own: Option<(usize, DeviceId)>,
    /// The only new pad, of the model that was created, and since when.
    twin: Option<(DeviceId, Instant)>,
    keys: KeyFeed,
}
impl Output for Feed {
    fn desk(&mut self, slot: usize, desk: Option<Desk>) {
        self.keys.send(slot, desk);
    }
    fn send(&mut self, slot: usize, pad: &Pad) -> Result<(), Refused> {
        let mut mail = self.shared.lock();
        if mail.status.phase == Phase::On && *mail.status.slot.get_or_insert(slot) == slot {
            if mail.fresh {
                mail.status.skipped += 1;
            }
            mail.pad = *pad;
            mail.fresh = true;
            self.shared.wake.notify_all();
        }
        Ok(())
    }
    fn screen(&mut self, seen: &[Seen; SLOTS]) -> [bool; SLOTS] {
        let mut mail = self.shared.lock();
        mail.beat = true;
        if let Some((slot, id)) = self.own {
            let gone = match seen[slot] {
                Seen::Skipped => false,
                Seen::Absent => true,
                Seen::Here(now, ..) => now != id,
            };
            if gone {
                self.own = None;
                if mail.running && !mail.stop {
                    // It could come back anywhere, and would no longer be known as ours.
                    mail.status.fault = Some("identity_lost");
                    mail.stop = true;
                    self.shared.wake.notify_all();
                }
            }
        }
        // A new pad may be ours while one is being created, and for a moment after an end
        // without having found it.
        let unsure = self.own.is_none()
            && (mail.running
                || (!mail.found && mail.ended.is_some_and(|end| end.elapsed() < SETTLE)));
        let (mut held, mut twins) = (0, None);
        let mut screened = std::array::from_fn(|i| match seen[i] {
            Seen::Skipped => self.own.is_some_and(|(slot, _)| slot == i),
            Seen::Absent => {
                self.known[i] = None;
                false
            }
            Seen::Here(id, pad, twin) => {
                if self.own == Some((i, id)) {
                    return true;
                }
                if self.known[i] == Some(id) {
                    return false;
                }
                if !unsure || self.own.is_some() {
                    self.known[i] = Some(id);
                    return false;
                }
                if mail.marker.is_some_and(|marker| same(&marker, &pad)) {
                    self.own = Some((i, id));
                    mail.found = true;
                    self.shared.wake.notify_all();
                }
                held += 1;
                twins = twin.then_some((i, id));
                true
            }
        });
        // GameInput shows the pad of this driver, but never its values. There it is told
        // apart by being alone, of the right model, and by staying.
        if held > 0 && self.own.is_none() && mail.marker.is_some() {
            let alone = twins.filter(|_| held == 1);
            let since = match (alone, self.twin) {
                (Some((_, id)), Some((same, since))) if same == id => since,
                _ => Instant::now(),
            };
            self.twin = alone.map(|(_, id)| (id, since));
            if let Some((i, id)) = alone.filter(|_| since.elapsed() >= TWIN) {
                self.own = Some((i, id));
                screened[i] = true;
                mail.found = true;
                self.shared.wake.notify_all();
            }
        }
        if mail.running && !mail.armed {
            mail.armed = true;
            self.shared.wake.notify_all();
        }
        screened
    }
}
impl Drop for Feed {
    fn drop(&mut self) {
        let mut mail = self.shared.lock();
        mail.stop = true;
        self.shared.wake.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, Sender, channel};

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Event {
        Created,
        Sent(Pad),
        Removed,
    }
    struct Fake {
        log: Sender<Event>,
        refuse_at: usize,
        sends: usize,
        slow: Duration,
    }
    impl Device for Fake {
        fn send(&mut self, pad: &Pad) -> Result<(), Refused> {
            thread::sleep(self.slow);
            self.sends += 1;
            if self.sends >= self.refuse_at {
                return Err(Refused);
            }
            let _ = self.log.send(Event::Sent(*pad));
            Ok(())
        }
    }
    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = self.log.send(Event::Removed);
        }
    }
    fn open(port: &Port, refuse_at: usize, slow: u64) -> Receiver<Event> {
        let (log, events) = channel();
        port.open(Some(0), move || {
            let _ = log.send(Event::Created);
            Ok(Fake {
                log,
                refuse_at,
                sends: 0,
                slow: Duration::from_millis(slow),
            })
        })
        .unwrap();
        events
    }
    const REAL: Seen = Seen::Here(DeviceId(1), PAD, false);
    const PAD: Pad = Pad {
        left: Stick { x: 0.5, y: 0. },
        right: Stick { x: 0., y: 0. },
        lt: 1.,
        rt: 0.,
        buttons: padforge_types::Buttons {
            a: true,
            b: false,
            x: false,
            y: false,
            up: false,
            down: false,
            left: false,
            right: false,
            start: false,
            back: false,
            lb: false,
            rb: false,
            ls: false,
            rs: false,
        },
    };
    fn only(first: Seen) -> [Seen; 4] {
        [first, Seen::Absent, Seen::Absent, Seen::Absent]
    }
    fn next(events: &Receiver<Event>) -> Event {
        events.recv_timeout(Duration::from_secs(5)).unwrap()
    }
    fn until(limit: u64, done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_millis(limit), "too slow");
            thread::sleep(Duration::from_millis(1));
        }
    }
    /// Up to the point where the pad is on, with ours seen on slot 1.
    fn opened(port: &Port, feed: &mut Feed, refuse_at: usize, slow: u64) -> Receiver<Event> {
        assert_eq!(feed.screen(&only(REAL)), [false; 4]);
        let events = open(port, refuse_at, slow);
        thread::sleep(Duration::from_millis(20));
        assert!(events.try_recv().is_err(), "created before the reader knew");
        assert_eq!(feed.screen(&only(REAL)), [false; 4]);
        assert_eq!(next(&events), Event::Created);
        let Event::Sent(marker) = next(&events) else {
            panic!("no marker")
        };
        until(1000, || port.0.lock().marker.is_some());
        for axis in [marker.left.x, marker.left.y, marker.right.x, marker.right.y] {
            assert!((0.003..0.02).contains(&axis.abs()), "{axis}");
        }
        // Another new pad is held back, but not taken for ours.
        let mut seen = only(REAL);
        seen[2] = Seen::Here(DeviceId(7), Pad::default(), false);
        assert_eq!(feed.screen(&seen), [false, false, true, false]);
        assert_eq!(port.status().phase, Phase::Opening);
        seen[1] = Seen::Here(DeviceId(8), marker, false);
        // Ours is known now, so the other one is welcome.
        assert_eq!(feed.screen(&seen), [false, true, false, false]);
        until(1000, || port.status().phase == Phase::On);
        assert_eq!(feed.screen(&seen), [false, true, false, false]);
        loop {
            match next(&events) {
                Event::Sent(pad) if pad == marker => {}
                other => {
                    assert_eq!(other, Event::Sent(Pad::default()));
                    break;
                }
            }
        }
        events
    }
    const OURS: [Seen; 4] = [
        REAL,
        Seen::Here(DeviceId(8), PAD, false),
        Seen::Absent,
        Seen::Absent,
    ];

    #[test]
    fn opens_feeds_and_closes_released() {
        let port = Port::default();
        let mut feed = port.feed();
        let events = opened(&port, &mut feed, usize::MAX, 0);
        assert_eq!(port.status().slot, Some(0));
        // Only the chosen pad gets there.
        feed.send(3, &PAD).unwrap();
        thread::sleep(Duration::from_millis(50));
        assert!(events.try_recv().is_err());
        feed.send(0, &PAD).unwrap();
        assert_eq!(next(&events), Event::Sent(PAD));
        assert_eq!(
            port.open(Some(0), || Err::<Fake, _>("x")),
            Err("output_busy")
        );
        assert!(port.close());
        assert_eq!(next(&events), Event::Sent(Pad::default()));
        assert_eq!(next(&events), Event::Removed);
        let status = port.status();
        assert_eq!((status.phase, status.fault), (Phase::Off, None));
        // The system may take a while to notice. It stays out until it is gone.
        assert_eq!(feed.screen(&OURS), [false, true, false, false]);
        let skipped = [REAL, Seen::Skipped, Seen::Absent, Seen::Absent];
        assert_eq!(feed.screen(&skipped), [false, true, false, false]);
        assert_eq!(feed.screen(&only(REAL)), [false; 4]);
        // Nothing is kept for later while it is off.
        for _ in 0..2 {
            feed.send(0, &PAD).unwrap();
        }
        assert_eq!(port.status().skipped, 0);
        assert!(events.try_recv().is_err());
    }

    #[test]
    fn a_silent_reader_releases_and_then_removes() {
        let port = Port::default();
        let mut feed = port.feed();
        let events = opened(&port, &mut feed, usize::MAX, 0);
        feed.send(0, &PAD).unwrap();
        assert_eq!(next(&events), Event::Sent(PAD));
        let start = Instant::now();
        // The round of the last state still counts as news once.
        assert_eq!(next(&events), Event::Sent(Pad::default()));
        assert!(start.elapsed() < SILENCE * 5 / 2, "{:?}", start.elapsed());
        // News without a new state is not silence, so there is nothing to release again.
        feed.screen(&OURS);
        thread::sleep(SILENCE);
        while events.try_recv().is_ok() {}
        for _ in 0..12 {
            feed.screen(&OURS);
            thread::sleep(Duration::from_millis(100));
        }
        assert!(events.try_recv().is_err());
        assert_eq!(port.status().phase, Phase::On);
        until(8000, || port.status().phase == Phase::Off);
        assert_eq!(port.status().fault, Some("reader_stopped"));
        assert_eq!(events.try_iter().last(), Some(Event::Removed));
    }

    #[test]
    fn a_refusal_or_a_lost_identity_removes_the_pad() {
        let port = Port::default();
        let mut feed = port.feed();
        let events = opened(&port, &mut feed, 1000, 0);
        // Ours came back as another connection, so it could be anywhere.
        let mut seen = OURS;
        seen[1] = Seen::Here(DeviceId(9), Pad::default(), false);
        feed.screen(&seen);
        until(1000, || port.status().phase == Phase::Off);
        assert_eq!(port.status().fault, Some("identity_lost"));
        assert_eq!(events.try_iter().last(), Some(Event::Removed));

        let port = Port::default();
        let mut feed = port.feed();
        let events = opened(&port, &mut feed, 3, 0);
        feed.send(0, &PAD).unwrap();
        until(1000, || port.status().phase == Phase::Off);
        assert_eq!(port.status().fault, Some("driver_refused"));
        assert_eq!(events.try_iter().last(), Some(Event::Removed));
    }

    #[test]
    fn never_turns_on_without_finding_its_own_pad() {
        let port = Port::default();
        let mut feed = port.feed();
        feed.screen(&only(REAL));
        let events = open(&port, usize::MAX, 0);
        let mut seen = only(REAL);
        seen[1] = Seen::Here(DeviceId(5), Pad::default(), false);
        let start = Instant::now();
        while port.0.lock().running {
            assert_eq!(feed.screen(&seen), [false, true, false, false]);
            assert_ne!(port.status().phase, Phase::On);
            assert!(start.elapsed() < Duration::from_secs(6));
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(port.status().fault, Some("not_identified"));
        assert_eq!(events.try_iter().last(), Some(Event::Removed));
        assert_eq!(feed.screen(&seen), [false, true, false, false]);
        thread::sleep(SETTLE);
        assert_eq!(feed.screen(&seen), [false; 4]);
    }

    #[test]
    fn a_silent_twin_is_found_only_when_alone_and_steady() {
        let port = Port::default();
        let mut feed = port.feed();
        feed.screen(&only(REAL));
        let (log, _events) = channel();
        port.open(None, move || {
            Ok(Fake {
                log,
                refuse_at: usize::MAX,
                sends: 0,
                slow: Duration::ZERO,
            })
        })
        .unwrap();
        feed.screen(&only(REAL));
        until(1000, || port.0.lock().marker.is_some());
        let twin = |id| Seen::Here(DeviceId(id), Pad::default(), true);
        let start = Instant::now();
        let mut run = |ms: u64, a: Seen, b: Seen| {
            let end = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < end {
                let screened = feed.screen(&[REAL, a, b, Seen::Absent]);
                assert_eq!(screened[..2], [false, true]);
                thread::sleep(Duration::from_millis(5));
            }
        };
        // Two of them, or one that came back, prove nothing yet.
        run(1100, twin(5), twin(6));
        run(250, twin(5), Seen::Absent);
        run(850, twin(7), Seen::Absent);
        assert_eq!(port.status().phase, Phase::Opening);
        run(400, twin(7), Seen::Absent);
        assert!(start.elapsed() < IDENTIFY);
        until(1000, || port.status().phase == Phase::On);
        // Nobody was chosen, so the first pad with something to say feeds it from now on.
        assert_eq!(port.status().slot, None);
        feed.send(2, &PAD).unwrap();
        feed.send(0, &PAD).unwrap();
        assert_eq!(port.status().slot, Some(2));
    }

    struct Humming(Sender<(u8, u8)>);
    impl Device for Humming {
        fn send(&mut self, _: &Pad) -> Result<(), Refused> {
            Ok(())
        }
        fn motors(&self) -> (u8, u8) {
            (200, 101)
        }
    }
    impl Drop for Humming {
        fn drop(&mut self) {
            // The motors have to be still by now.
            let _ = self.0.send((255, 255));
        }
    }
    struct Shaker(Sender<(u8, u8)>, u32);
    impl Shake for Shaker {
        fn shake(&mut self, slot: usize, motors: (u8, u8)) -> Result<(), Refused> {
            assert_eq!(slot, 0);
            self.0.send(motors).unwrap();
            self.1 += 1;
            // The first command to stop is lost.
            if self.1 == 3 { Err(Refused) } else { Ok(()) }
        }
    }
    #[test]
    fn vibration_is_limited_and_always_ends() {
        let port = Port::default();
        let mut feed = port.feed();
        feed.screen(&only(REAL));
        let (log, asked) = channel();
        let other = log.clone();
        port.open_with(
            Some(0),
            move || Ok(Humming(other)),
            move || Some(Shaker(log, 0)),
        )
        .unwrap();
        feed.screen(&only(REAL));
        until(1000, || port.0.lock().marker.is_some());
        let marker = port.0.lock().marker.unwrap();
        let own = Seen::Here(DeviceId(9), marker, false);
        let mut run = |ms: u64, fed: bool| {
            let end = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < end {
                feed.screen(&[REAL, own, Seen::Absent, Seen::Absent]);
                if fed {
                    feed.send(0, &PAD).unwrap();
                }
                thread::sleep(Duration::from_millis(4));
            }
            asked.try_iter().collect::<Vec<_>>()
        };
        // Off until somebody turns it on.
        assert_eq!(run(200, true), []);
        assert_eq!(port.status().vibration, 0);
        port.set_vibration(50);
        assert_eq!(run(150, true), [(100, 50)]);
        port.set_vibration(200);
        assert_eq!(port.status().vibration, 100);
        assert_eq!(run(150, true), [(200, 101)]);
        port.set_quiet(true);
        // Tried again until the pad takes it.
        assert_eq!(run(800, true), [(0, 0), (0, 0)]);
        port.set_quiet(false);
        assert_eq!(run(150, true), [(200, 101)]);
        // The source pad left. The reader goes on.
        assert_eq!(run(800, false), [(0, 0)]);
        assert_eq!(run(150, true), [(200, 101)]);
        assert!(port.close());
        assert_eq!(asked.try_iter().collect::<Vec<_>>(), [(0, 0), (255, 255)]);
    }

    #[test]
    fn failures_to_start_leave_it_off() {
        let port = Port::default();
        assert_eq!(
            port.open(Some(4), || Err::<Fake, _>("x")),
            Err("invalid_slot")
        );
        port.open(Some(0), || Err::<Fake, _>("driver_missing"))
            .unwrap();
        // Without a reader nothing is created.
        until(5000, || port.status().phase == Phase::Off);
        assert_eq!(port.status().fault, Some("reader_stopped"));
        let mut feed = port.feed();
        port.open(Some(0), || Err::<Fake, _>("driver_missing"))
            .unwrap();
        feed.screen(&only(REAL));
        until(1000, || port.status().phase == Phase::Off);
        assert_eq!(port.status().fault, Some("driver_missing"));
        port.open(Some(0), || -> Result<Fake, _> {
            panic!("expected by the test")
        })
        .unwrap();
        feed.screen(&only(REAL));
        until(1000, || port.status().phase == Phase::Off);
        assert_eq!(port.status().fault, Some("thread_failed"));
        assert!(port.close());
    }

    #[test]
    fn a_slow_driver_never_holds_the_reader_and_gets_the_last_state() {
        let port = Port::default();
        let mut feed = port.feed();
        let events = opened(&port, &mut feed, usize::MAX, 40);
        let mut last = PAD;
        let mut worst = Duration::ZERO;
        for i in 0..100 {
            last.lt = i as f32 / 100.;
            let start = Instant::now();
            feed.send(0, &last).unwrap();
            worst = worst.max(start.elapsed());
            thread::sleep(Duration::from_millis(1));
        }
        assert!(worst < Duration::from_millis(30), "{worst:?}");
        until(2000, || !port.0.lock().fresh);
        assert!(port.status().skipped > 50);
        assert!(port.status().worst_us >= 40_000);
        // The end of the reader is the end of the pad.
        drop(feed);
        until(2000, || port.status().phase == Phase::Off);
        assert_eq!(port.status().fault, None);
        let all: Vec<_> = events.try_iter().collect();
        assert_eq!(
            all[all.len() - 3..],
            [
                Event::Sent(last),
                Event::Sent(Pad::default()),
                Event::Removed
            ]
        );
    }
}
