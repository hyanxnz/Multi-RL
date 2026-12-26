//! Shared value types for the standard two-stick gamepad subset.

mod desk;
pub use desk::{Desk, Key, Keys};

use std::time::Duration;

/// Scoped to one connection. Never a slot or a persistent hardware identifier.
#[derive(serde::Serialize, Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeviceId(pub u64);

#[derive(serde::Serialize, Clone, Copy, Debug, Eq, PartialEq)]
pub enum Source {
    XInput,
    GameInput,
    Simulation,
}

#[derive(serde::Serialize, Clone, Copy, Debug, Eq, PartialEq)]
pub enum Timestamp {
    /// Elapsed time from the start of a deterministic trace.
    Synthetic(Duration),
    /// Monotonic time relative to session start at the reader.
    Arrival(Duration),
}

#[derive(serde::Serialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Stick<T> {
    pub x: T,
    pub y: T,
}

/// X points right, Y points up. The hat uses the four D-pad button positions.
#[derive(serde::Serialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Gamepad<Axis, Trigger> {
    pub left: Stick<Axis>,
    pub right: Stick<Axis>,
    pub lt: Trigger,
    pub rt: Trigger,
    pub buttons: Buttons,
}

/// Logical buttons independent of the native wire representation.
#[derive(serde::Serialize, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Buttons {
    pub a: bool,
    pub b: bool,
    pub x: bool,
    pub y: bool,
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub start: bool,
    pub back: bool,
    pub lb: bool,
    pub rb: bool,
    pub ls: bool,
    pub rs: bool,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq)]
pub struct Sample<T> {
    pub source: Source,
    pub device_id: DeviceId,
    pub timestamp: Timestamp,
    pub seq: u64,
    pub payload: T,
}

pub type RawGamepad = Gamepad<i16, u8>;
pub type RawReport = Sample<RawGamepad>;
pub type InputState = Sample<Gamepad<f32, f32>>;

impl Buttons {
    pub const NAMES: [&'static str; 14] = [
        "A", "B", "X", "Y", "Up", "Down", "Left", "Right", "Start", "Back", "LB", "RB", "LS", "RS",
    ];

    /// The inverse of `mask`. Other bits are ignored.
    pub fn from_mask(mask: u16) -> Self {
        let on = |i: u16| mask & (1 << i) != 0;
        Self {
            a: on(0),
            b: on(1),
            x: on(2),
            y: on(3),
            up: on(4),
            down: on(5),
            left: on(6),
            right: on(7),
            start: on(8),
            back: on(9),
            lb: on(10),
            rb: on(11),
            ls: on(12),
            rs: on(13),
        }
    }

    pub fn mask(self) -> u16 {
        [
            self.a, self.b, self.x, self.y, self.up, self.down, self.left, self.right, self.start,
            self.back, self.lb, self.rb, self.ls, self.rs,
        ]
        .into_iter()
        .enumerate()
        .fold(0, |bits, (i, b)| bits | (u16::from(b) << i))
    }
}

#[derive(serde::Serialize, Clone, Copy, Debug, Eq, PartialEq)]
pub struct Capabilities {
    pub standard_gamepad: bool,
    pub rumble: bool,
}

/// One value per stick.
#[derive(serde::Serialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Sides<T> {
    pub left: T,
    pub right: T,
}

/// One stick after the optional processing. The original stays in the input state.
#[derive(serde::Serialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct ProcessedStick {
    /// After calibration, before the profile.
    pub calibrated: Stick<f32>,
    /// After the profile, before smoothing.
    pub target: Stick<f32>,
    /// Final value. Preview only, never sent to a game.
    pub output: Stick<f32>,
    /// Axes past the calibrated range.
    pub beyond: Stick<bool>,
    /// The response asked for more than the configured limit.
    pub limited: bool,
}

/// One trigger after the optional processing. The original stays in the input state.
#[derive(serde::Serialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct ProcessedTrigger {
    /// Preview only, never sent to a game.
    pub output: f32,
    /// Always false without a digital threshold.
    pub pressed: bool,
}

/// Outline of one stick's settings, in the coordinates of the calibrated input.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct StickShape {
    /// Where the output starts, by direction.
    pub neutral: Vec<Stick<f32>>,
    /// Where the output stops growing, by direction.
    pub full: Vec<Stick<f32>>,
    /// Half width of the region where one axis is zero while the other one is active, for
    /// distances of the other one from 0 to 1 in equal steps.
    pub bands: Stick<Vec<f32>>,
    /// Output length for an input along +X, from 0 to 1 in equal steps.
    pub response: Vec<f32>,
    /// The chosen curve on its own, from 0 to 1 in equal steps.
    pub curve: Vec<f32>,
}

/// Drawing of one trigger's settings.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct TriggerShape {
    /// Output for each travel, from 0 to 1 in equal steps.
    pub response: Vec<f32>,
    /// The chosen curve on its own, from 0 to 1 in equal steps.
    pub curve: Vec<f32>,
}

/// Per-sample API values. VID/PID describe a product, never a physical unit.
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq)]
pub struct NativePad {
    pub vid: u32,
    pub pid: u32,
    pub family: u32,
    pub axes: u32,
    pub buttons: u32,
    pub wireless: bool,
    pub layout: u32,
    pub mask: u32,
    pub values: [f32; 6],
    /// Time since the API produced this reading. Grows while an idle pad sends nothing.
    pub age_ms: u64,
    /// Distinct readings observed in this session. Polls repeating one do not count.
    pub readings: u64,
}

#[derive(serde::Serialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Percentiles {
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
}

/// Edge of a stick compared with a circle of radius one, over the directions seen.
#[derive(serde::Serialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Fit {
    pub low: f64,
    pub high: f64,
    /// Mean distance to the reference, whatever the side.
    pub error: f64,
}
