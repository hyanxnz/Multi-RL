//! One owner of the system DLL per polling worker, four independent readers.
#![cfg(all(windows, feature = "xinput"))]
use padforge_backend::{InputBackend, InputError};
use padforge_types::{
    Buttons, Capabilities, DeviceId, RawGamepad, RawReport, Source, Stick, Timestamp,
};
use std::{cell::Cell, io, rc::Rc, time::Instant};
use windows_sys::Win32::{
    Foundation::{ERROR_DEVICE_NOT_CONNECTED, ERROR_SUCCESS, FARPROC, FreeLibrary, HMODULE},
    System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
    UI::Input::XboxController::*,
};
type Slot = Result<Option<XINPUT_GAMEPAD>, u32>;

fn classify(code: u32, state: XINPUT_STATE) -> Slot {
    match code {
        ERROR_SUCCESS => Ok(Some(state.Gamepad)),
        ERROR_DEVICE_NOT_CONNECTED => Ok(None),
        other => Err(other),
    }
}

struct Module(HMODULE);
impl Drop for Module {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY: unique owner of one successful LoadLibraryExW reference.
        unsafe {
            FreeLibrary(self.0);
        }
    }
}
type Reader = Rc<dyn Fn(u32) -> Slot>;

#[allow(unsafe_code)]
fn symbol(name: &std::ffi::CStr) -> io::Result<(Module, FARPROC)> {
    // SAFETY: terminated names. System32 only. The library stays while the module does.
    unsafe {
        let handle = LoadLibraryExW(
            windows_sys::core::w!("xinput1_4.dll"),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let module = Module(handle);
        let symbol = GetProcAddress(module.0, name.as_ptr().cast());
        if symbol.is_none() {
            return Err(io::Error::last_os_error());
        }
        Ok((module, symbol))
    }
}
#[allow(unsafe_code)]
fn load() -> io::Result<Reader> {
    let (module, symbol) = symbol(c"XInputGetState")?;
    // SAFETY: the closure holds the library for the entire lifetime of the generated
    // windows-sys function type.
    unsafe {
        let read = std::mem::transmute::<FARPROC, XInputGetState>(symbol);
        Ok(Rc::new(move |slot| {
            let _guard = &module;
            let mut state = XINPUT_STATE::default();
            // SAFETY: the caller uses indices 0..4 and an exclusive initialized out buffer.
            let status = read(slot, &mut state);
            classify(status, state)
        }))
    }
}

/// Makes a pad vibrate. The only thing in this crate that is not a reading.
pub struct Motors {
    set: XInputSetState,
    _module: Module,
}
impl Motors {
    #[allow(unsafe_code)]
    pub fn load() -> io::Result<Self> {
        let (module, symbol) = symbol(c"XInputSetState")?;
        Ok(Self {
            // SAFETY: the generated type of this same function. Kept next to its library.
            set: unsafe { std::mem::transmute::<FARPROC, XInputSetState>(symbol) },
            _module: module,
        })
    }
    /// Strong and weak motor. It stays like this until the next call, even after the
    /// process ends.
    #[allow(unsafe_code)]
    pub fn set(&mut self, slot: usize, large: u8, small: u8) -> Result<(), InputError> {
        if slot > 3 {
            return Err(InputError::Disconnected);
        }
        let state = XINPUT_VIBRATION {
            wLeftMotorSpeed: u16::from(large) * 257,
            wRightMotorSpeed: u16::from(small) * 257,
        };
        // SAFETY: an index in 0..4 and an initialized value that is only read by the call.
        match unsafe { (self.set)(slot as u32, &state) } {
            ERROR_SUCCESS => Ok(()),
            ERROR_DEVICE_NOT_CONNECTED => Err(InputError::Disconnected),
            other => Err(InputError::Win32(other)),
        }
    }
}

#[cfg(feature = "probe")]
pub fn probe() -> io::Result<[Slot; 4]> {
    let read = load()?;
    Ok(std::array::from_fn(|i| read(i as u32)))
}

fn decode(p: XINPUT_GAMEPAD) -> RawGamepad {
    let has = |mask| p.wButtons & mask != 0;
    RawGamepad {
        left: Stick {
            x: p.sThumbLX,
            y: p.sThumbLY,
        },
        right: Stick {
            x: p.sThumbRX,
            y: p.sThumbRY,
        },
        lt: p.bLeftTrigger,
        rt: p.bRightTrigger,
        buttons: Buttons {
            a: has(XINPUT_GAMEPAD_A),
            b: has(XINPUT_GAMEPAD_B),
            x: has(XINPUT_GAMEPAD_X),
            y: has(XINPUT_GAMEPAD_Y),
            up: has(XINPUT_GAMEPAD_DPAD_UP),
            down: has(XINPUT_GAMEPAD_DPAD_DOWN),
            left: has(XINPUT_GAMEPAD_DPAD_LEFT),
            right: has(XINPUT_GAMEPAD_DPAD_RIGHT),
            start: has(XINPUT_GAMEPAD_START),
            back: has(XINPUT_GAMEPAD_BACK),
            lb: has(XINPUT_GAMEPAD_LEFT_SHOULDER),
            rb: has(XINPUT_GAMEPAD_RIGHT_SHOULDER),
            ls: has(XINPUT_GAMEPAD_LEFT_THUMB),
            rs: has(XINPUT_GAMEPAD_RIGHT_THUMB),
        },
    }
}

pub struct XInput {
    reader: Reader,
    ids: Rc<Cell<u64>>,
    slot: u32,
    session: Option<(DeviceId, Instant, u64)>,
}
pub fn readers() -> io::Result<[XInput; 4]> {
    Ok(with_reader(load()?))
}
fn with_reader(reader: Reader) -> [XInput; 4] {
    let ids = Rc::new(Cell::new(0));
    std::array::from_fn(|i| XInput {
        reader: reader.clone(),
        ids: ids.clone(),
        slot: i as u32,
        session: None,
    })
}
impl XInput {
    fn sample(&self) -> Result<RawGamepad, InputError> {
        (self.reader)(self.slot)
            .map_err(InputError::Win32)?
            .map(decode)
            .ok_or(InputError::Disconnected)
    }
    pub fn poll(&mut self) -> Result<RawReport, InputError> {
        if self.session.is_none() {
            self.open(self.slot)?;
        }
        self.read()
    }
}
impl InputBackend for XInput {
    type Token = u32;
    fn source(&self) -> Source {
        Source::XInput
    }
    fn detect(&self) -> Result<Vec<u32>, InputError> {
        match self.sample() {
            Ok(_) => Ok(vec![self.slot]),
            Err(InputError::Disconnected) => Ok(vec![]),
            Err(e) => Err(e),
        }
    }
    fn open(&mut self, token: u32) -> Result<DeviceId, InputError> {
        if self.session.is_some() {
            return Err(InputError::AlreadyOpen);
        }
        if token != self.slot {
            return Err(InputError::Unsupported);
        }
        self.sample()?;
        let next = self
            .ids
            .get()
            .checked_add(1)
            .ok_or(InputError::SessionExhausted)?;
        self.ids.set(next);
        let id = DeviceId(next);
        self.session = Some((id, Instant::now(), 0));
        Ok(id)
    }
    fn capabilities(&self) -> Result<Capabilities, InputError> {
        self.session.ok_or(InputError::Closed)?;
        Ok(Capabilities {
            standard_gamepad: true,
            rumble: false,
        })
    }
    fn read(&mut self) -> Result<RawReport, InputError> {
        let (device_id, start, seq) = self.session.take().ok_or(InputError::Closed)?;
        let payload = self.sample()?;
        let timestamp = Timestamp::Arrival(start.elapsed());
        self.session = Some((
            device_id,
            start,
            seq.checked_add(1).ok_or(InputError::SessionExhausted)?,
        ));
        Ok(RawReport {
            source: self.source(),
            device_id,
            timestamp,
            seq,
            payload,
        })
    }
    fn close(&mut self) {
        self.session = None;
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_success_exposes_state() {
        let mut state = XINPUT_STATE::default();
        state.Gamepad.bRightTrigger = 39;
        assert_eq!(
            classify(ERROR_SUCCESS, state)
                .unwrap()
                .unwrap()
                .bRightTrigger,
            39
        );
        assert!(matches!(
            classify(ERROR_DEVICE_NOT_CONNECTED, state),
            Ok(None)
        ));
        assert!(matches!(classify(5, state), Err(5)));
    }

    #[test]
    fn gamepad_layout_matches_win32() {
        assert_eq!(size_of::<XINPUT_GAMEPAD>(), 12);
        assert_eq!(size_of::<XINPUT_STATE>(), 16);
        assert_eq!(std::mem::offset_of!(XINPUT_STATE, Gamepad), 4);
    }

    #[test]
    fn readers_isolate_slots_and_clear_failed_sessions() {
        let state = Rc::new(Cell::new(true));
        let present = state.clone();
        let mut pads = with_reader(Rc::new(move |i| match i {
            0 if !present.get() => Ok(None),
            3 => Err(5),
            _ => Ok(Some(Default::default())),
        }));
        assert_eq!(pads[0].read(), Err(InputError::Closed));
        assert_eq!(pads[0].detect(), Ok(vec![0]));
        assert_eq!(pads[0].open(1), Err(InputError::Unsupported));
        let id = pads[0].open(0).unwrap();
        assert_ne!(id, pads[1].poll().unwrap().device_id);
        assert!(pads[0].capabilities().unwrap().standard_gamepad);
        assert_eq!(pads[0].open(0), Err(InputError::AlreadyOpen));
        assert_eq!(pads[0].rumble(0, 0), Err(InputError::Unsupported));
        let a = pads[0].read().unwrap();
        assert_eq!(a.source, Source::XInput);
        assert_eq!(pads[0].poll().unwrap().seq, a.seq + 1);
        state.set(false);
        assert_eq!(pads[0].poll(), Err(InputError::Disconnected));
        assert_eq!(pads[0].capabilities(), Err(InputError::Closed));
        assert_eq!(pads[3].poll(), Err(InputError::Win32(5)));
        state.set(true);
        assert_ne!(pads[0].poll().unwrap().device_id, id);
        pads[0].close();
        assert_eq!(pads[0].read(), Err(InputError::Closed));
    }
    #[test]
    fn logical_button_layout_and_native_axes() {
        for (i, mask) in [
            4096, 8192, 16384, 32768, 1, 2, 4, 8, 16, 32, 256, 512, 64, 128,
        ]
        .into_iter()
        .enumerate()
        {
            let p = decode(XINPUT_GAMEPAD {
                wButtons: mask,
                sThumbLX: -5,
                sThumbLY: 1,
                sThumbRX: 9,
                sThumbRY: -3,
                bLeftTrigger: 12,
                bRightTrigger: 211,
            });
            assert_eq!(p.buttons.mask(), 1 << i);
            assert_eq!(
                (p.left.x, p.left.y, p.right.x, p.right.y, p.lt, p.rt),
                (-5, 1, 9, -3, 12, 211)
            );
        }
    }
}
