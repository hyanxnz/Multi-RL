//! A virtual Xbox 360 pad through the ViGEmBus driver, when the user already has it.
//! Never installs, updates or removes the driver.
#![cfg(all(windows, feature = "vigem"))]
use padforge_output::{Device, Pad, Refused};
use padforge_types::Buttons;
use std::{ffi::c_void, ptr::NonNull};

#[allow(unsafe_code)]
unsafe extern "C" {
    fn pf_vigem_open(out: *mut *mut c_void) -> u32;
    fn pf_vigem_close(pad: *mut c_void);
    fn pf_vigem_send(pad: *mut c_void, buttons: u16, triggers: *const u8, axes: *const i16) -> u32;
    fn pf_vigem_motors(pad: *mut c_void) -> u32;
}
const DONE: u32 = 0x2000_0000;

fn fault(code: u32) -> &'static str {
    match code {
        0xE000_0001 => "driver_missing",
        0xE000_0002 => "driver_full",
        0xE000_0008 => "driver_version",
        _ => "driver_error",
    }
}

/// Exists while this value does. Not `Send`: the client is not safe across threads.
pub struct VirtualPad(NonNull<c_void>);
impl VirtualPad {
    /// Waits for the driver, without a limit. Use a thread of its own.
    #[allow(unsafe_code)]
    pub fn open() -> Result<Self, &'static str> {
        let mut pad = std::ptr::null_mut();
        // SAFETY: a valid place for one pointer, only written on success.
        let code = unsafe { pf_vigem_open(&mut pad) };
        if code != DONE {
            return Err(fault(code));
        }
        NonNull::new(pad).map(Self).ok_or("driver_error")
    }
}
impl Device for VirtualPad {
    #[allow(unsafe_code)]
    fn send(&mut self, pad: &Pad) -> Result<(), Refused> {
        let (buttons, triggers, axes) = encode(pad);
        // SAFETY: the pointer is alive until the drop, and the arrays have the two and four
        // values that the other side reads before returning.
        let code =
            unsafe { pf_vigem_send(self.0.as_ptr(), buttons, triggers.as_ptr(), axes.as_ptr()) };
        if code == DONE { Ok(()) } else { Err(Refused) }
    }
    #[allow(unsafe_code)]
    fn motors(&self) -> (u8, u8) {
        // SAFETY: the pointer is alive until the drop. Only reads an atomic value.
        let [.., large, small] = unsafe { pf_vigem_motors(self.0.as_ptr()) }.to_be_bytes();
        (large, small)
    }
}
impl Drop for VirtualPad {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY: single owner, and the last use of the pointer.
        unsafe { pf_vigem_close(self.0.as_ptr()) }
    }
}

/// The order of `Buttons::mask`, in the bits of the driver, the same as in XInput.
const BITS: [u16; 14] = [
    0x1000, 0x2000, 0x4000, 0x8000, 1, 2, 4, 8, 0x10, 0x20, 0x100, 0x200, 0x40, 0x80,
];
fn encode(pad: &Pad) -> (u16, [u8; 2], [i16; 4]) {
    // The inverse of the normalization. A cast turns NaN into zero and never overflows.
    let axis = |v: f32| (v * if v < 0. { 32768. } else { 32767. }).round() as i16;
    let trigger = |v: f32| (v * 255.).round() as u8;
    let mask = Buttons::mask(pad.buttons);
    let buttons = (0..14)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| BITS[i])
        .sum();
    (
        buttons,
        [trigger(pad.lt), trigger(pad.rt)],
        [pad.left.x, pad.left.y, pad.right.x, pad.right.y].map(axis),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use padforge_types::Stick;

    #[test]
    fn every_native_value_survives_the_way_back() {
        for n in i16::MIN..=i16::MAX {
            let v = f32::from(n) / if n < 0 { 32768. } else { 32767. };
            let pad = Pad {
                left: Stick { x: v, y: -v },
                right: Stick { x: 0., y: v },
                ..Default::default()
            };
            let (_, _, axes) = encode(&pad);
            assert_eq!((axes[0], axes[2], axes[3]), (n, 0, n));
            assert!((i32::from(axes[1]) + i32::from(n)).abs() <= 1);
        }
        for n in 0..=u8::MAX {
            let pad = Pad {
                lt: f32::from(n) / 255.,
                rt: f32::from(255 - n) / 255.,
                ..Default::default()
            };
            assert_eq!(encode(&pad).1, [n, 255 - n]);
        }
    }
    #[test]
    fn buttons_never_mix_and_bad_numbers_never_press() {
        // XINPUT_GAMEPAD_A to XINPUT_GAMEPAD_RIGHT_THUMB, in the order of `Buttons::NAMES`.
        for (i, bit) in [
            4096, 8192, 16384, 32768, 1, 2, 4, 8, 16, 32, 256, 512, 64, 128,
        ]
        .into_iter()
        .enumerate()
        {
            let pad = Pad {
                buttons: Buttons::from_mask(1 << i),
                ..Default::default()
            };
            assert_eq!(encode(&pad).0, bit);
        }
        let all = Pad {
            buttons: Buttons::from_mask(u16::MAX),
            ..Default::default()
        };
        assert_eq!(encode(&all).0, 0xF3FF);
        let bad = Pad {
            left: Stick { x: f32::NAN, y: 9. },
            right: Stick {
                x: -9.,
                y: f32::NEG_INFINITY,
            },
            lt: f32::NAN,
            rt: -1.,
            ..Default::default()
        };
        assert_eq!(encode(&bad), (0, [0, 0], [0, i16::MAX, i16::MIN, i16::MIN]));
    }
    #[test]
    fn faults_of_the_client_have_a_name() {
        assert_eq!(fault(0xE000_0001), "driver_missing");
        assert_eq!(fault(0xE000_0008), "driver_version");
        assert_eq!(fault(0xE000_0006), "driver_error");
    }
}
