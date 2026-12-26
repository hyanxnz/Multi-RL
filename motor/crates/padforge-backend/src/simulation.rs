//! One synthetic pad. Each session replays the same three frames then disconnects.
use super::*;
use padforge_types::{Buttons, RawGamepad, Stick, Timestamp};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SimulatedPad;

/// Cyclic synthetic trace at 100 Hz. No device, timers or output APIs.
pub fn demo_frame(seq: u64) -> RawReport {
    use std::f32::consts::TAU;
    let angle = (seq % 800) as f32 * TAU / 800.0;
    let wave = |t: f32| (t.sin() * 27000.0) as i16;
    let trigger = |t: f32| ((t.sin() + 1.0) * 127.5) as u8;
    let key = seq / 45 % 14;
    RawReport {
        source: Source::Simulation,
        device_id: DeviceId(1),
        seq,
        timestamp: Timestamp::Synthetic(Duration::from_millis(seq * 10)),
        payload: RawGamepad {
            left: Stick {
                x: wave(angle),
                y: wave(angle + TAU / 4.0),
            },
            right: Stick {
                x: wave(2.0 * angle),
                y: wave(-angle),
            },
            lt: trigger(angle),
            rt: trigger(angle + TAU / 2.0),
            buttons: Buttons {
                a: key == 0,
                b: key == 1,
                x: key == 2,
                y: key == 3,
                up: key == 4,
                down: key == 5,
                left: key == 6,
                right: key == 7,
                start: key == 8,
                back: key == 9,
                lb: key == 10,
                rb: key == 11,
                ls: key == 12,
                rs: key == 13,
            },
        },
    }
}

#[derive(Default)]
pub struct Simulator {
    last_session: u64,
    next_frame: Option<u64>,
}

impl InputBackend for Simulator {
    type Token = SimulatedPad;

    fn source(&self) -> Source {
        Source::Simulation
    }

    fn detect(&self) -> Result<Vec<SimulatedPad>, InputError> {
        Ok(vec![SimulatedPad])
    }

    fn open(&mut self, _: SimulatedPad) -> Result<DeviceId, InputError> {
        if self.next_frame.is_some() {
            return Err(InputError::AlreadyOpen);
        }
        self.last_session = self
            .last_session
            .checked_add(1)
            .ok_or(InputError::SessionExhausted)?;
        self.next_frame = Some(0);
        Ok(DeviceId(self.last_session))
    }

    fn capabilities(&self) -> Result<Capabilities, InputError> {
        self.next_frame.ok_or(InputError::Closed)?;
        Ok(Capabilities {
            standard_gamepad: true,
            rumble: false,
        })
    }

    fn read(&mut self) -> Result<RawReport, InputError> {
        let seq = self.next_frame.ok_or(InputError::Closed)?;
        let payload = match seq {
            0 | 2 => RawGamepad::default(),
            1 => RawGamepad {
                left: Stick {
                    x: i16::MIN,
                    y: i16::MAX,
                },
                right: Stick { x: 16384, y: -8192 },
                lt: 127,
                rt: 255,
                buttons: Buttons {
                    a: true,
                    up: true,
                    ..Default::default()
                },
            },
            _ => {
                self.close();
                return Err(InputError::Disconnected);
            }
        };
        self.next_frame = Some(seq + 1);
        Ok(RawReport {
            source: self.source(),
            device_id: DeviceId(self.last_session),
            timestamp: Timestamp::Synthetic(Duration::from_millis(10 * seq)),
            seq,
            payload,
        })
    }

    fn close(&mut self) {
        self.next_frame = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operations_require_an_open_session() {
        let mut sim = Simulator::default();
        assert_eq!(sim.read(), Err(InputError::Closed));
        assert_eq!(sim.capabilities(), Err(InputError::Closed));
        let id = sim.open(SimulatedPad).unwrap();
        assert_eq!(sim.open(SimulatedPad), Err(InputError::AlreadyOpen));
        assert_eq!(sim.read().unwrap().device_id, id);
        sim.close();
        sim.close();
        assert_eq!(sim.read(), Err(InputError::Closed));
    }

    #[test]
    fn reports_unsupported_feedback() {
        let mut sim = Simulator::default();
        sim.open(SimulatedPad).unwrap();
        let caps = sim.capabilities().unwrap();
        assert!(caps.standard_gamepad && !caps.rumble);
        assert_eq!(sim.rumble(1, 1), Err(InputError::Unsupported));
    }

    #[test]
    fn reconnect_restarts_trace_in_a_new_session() {
        let mut sim = Simulator::default();
        let token = sim.detect().unwrap()[0];
        let first = sim.open(token).unwrap();
        let report = sim.read().unwrap();
        sim.read().unwrap();
        sim.read().unwrap();
        assert_eq!(sim.read(), Err(InputError::Disconnected));
        assert_eq!(sim.read(), Err(InputError::Closed));
        let second = sim.open(token).unwrap();
        assert_ne!(first, second);
        assert_eq!(
            sim.read().unwrap(),
            RawReport {
                device_id: second,
                ..report
            }
        );
    }
}
