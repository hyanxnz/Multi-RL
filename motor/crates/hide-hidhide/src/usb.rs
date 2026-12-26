//! Restarts the USB port of a pad, which Windows treats as pulling the cable and putting it
//! back. Needs to run as administrator.
use crate::{Pad, control, interface, model, number, parent};
use std::{fs::OpenOptions, os::windows::io::AsRawHandle};
use windows_sys::Win32::Devices::Usb::{
    GUID_DEVINTERFACE_USB_HUB, IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX,
    IOCTL_USB_HUB_CYCLE_PORT,
};

/// `VID_3537&PID_10A0` as the two numbers that the port tells, the second one higher.
fn numbers(id: &str) -> Option<u32> {
    let model = model(id)?;
    let part = |at| u32::from_str_radix(model.get(at..at + 4)?, 16).ok();
    Some(part(4)? | part(13)? << 16)
}
/// The device on the port. A pad with other functions, such as a keyboard, is a part of it.
fn device(part: &str) -> Option<String> {
    if part.contains("&MI_") {
        parent(part)
    } else {
        Some(part.to_owned())
    }
}
pub fn restart(pad: &Pad) -> Result<(), &'static str> {
    let device = pad.parts.first().and_then(|part| device(part));
    let device = device.ok_or("port_unknown")?;
    let expected = numbers(&device).ok_or("port_unknown")?;
    let port = number(&device).ok_or("port_unknown")?;
    let hub = parent(&device).and_then(|hub| interface(&hub, &GUID_DEVINTERFACE_USB_HUB));
    let hub = OpenOptions::new()
        .write(true)
        .open(hub.ok_or("port_unknown")?)
        .map_err(|_| "port_refused")?;
    let hub = hub.as_raw_handle();
    let mut found = [0u32; 128];
    let mut ask = [0u32; 128];
    ask[0] = port;
    control(
        hub,
        IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX,
        &ask,
        &mut found,
    )
    .ok_or("port_refused")?;
    // The number of the port, 8 bytes of the description of the device, and then its model.
    if found[3] != expected {
        return Err("port_changed");
    }
    let mut done = [0u32; 2];
    control(hub, IOCTL_USB_HUB_CYCLE_PORT, &[port, 0], &mut done).ok_or("port_refused")?;
    if done[1] == 0 {
        Ok(())
    } else {
        Err("port_refused")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_model_is_compared_as_the_port_tells_it() {
        assert_eq!(numbers(r"USB\VID_3537&PID_10A0\1"), Some(0x10A0_3537));
        assert_eq!(numbers(r"USB\VID_35G7&PID_10A0\1"), None);
        assert_eq!(numbers(r"USB\ROOT_HUB30\1"), None);
    }
    #[test]
    fn an_unknown_pad_never_restarts_anything() {
        for parts in [vec![], vec![r"USB\VID_FFFF&PID_FFFF\0".to_owned()]] {
            assert_eq!(restart(&Pad { parts }), Err("port_unknown"));
        }
    }
}
