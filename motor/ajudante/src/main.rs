//! From PadForge. The only part of Multi-RL that runs as administrator. Restarts the USB port of the pads
//! that are hidden, and gives them back when the engine asks or disappears. Never told which
//! device to touch: only a pad that is in the list of HidHide counts.
#![windows_subsystem = "windows"]
#[cfg(windows)]
fn main() {
    use hide_hidhide::{HidHide, helper, pads, usb};
    use padforge_hide::{Filter, Hiding};
    use std::process::exit;

    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let (pipe, note) = match args[..] {
        // Installs or removes, and tells how it went.
        ["setup", folder] => exit(padforge_setup::install(folder.as_ref()).code()),
        ["remove"] => exit(padforge_setup::remove().code()),
        // Started by Windows, already allowed.
        ["task"] => match helper::own_place() {
            Some(place) => place,
            None => return,
        },
        [pipe, note] => (pipe.to_owned(), note.into()),
        _ => return,
    };
    // Tells if there was at least one and all of them were restarted.
    let restart = |hidden: &[String]| {
        let pads = pads().unwrap_or_default();
        let mut hidden = pads.iter().filter(|pad| {
            let part = pad.parts.first();
            part.is_some_and(|part| hidden.iter().any(|d| d.eq_ignore_ascii_case(part)))
        });
        let first = hidden.next().map(usb::restart);
        first == Some(Ok(())) && hidden.all(|pad| usb::restart(pad).is_ok())
    };
    // The file stays. Only the engine, which is not administrator, removes it.
    let hiding = &mut Hiding::new(HidHide, note);
    helper::serve(&pipe, |ask| match ask {
        helper::Ask::Restart => HidHide.read().is_ok_and(|lists| restart(&lists.devices)),
        helper::Ask::GiveBack => match hiding.undo() {
            Ok(devices) => {
                // Without any pad connected there is nothing to restart.
                devices.is_empty() || pads().is_ok_and(|p| p.is_empty()) || restart(&devices)
            }
            Err(_) => false,
        },
    });
}
#[cfg(not(windows))]
fn main() {}
