//! The HidHide driver, through the interface described in its DEVELOPER.md, and the list of
//! Xbox pads that Windows has. Nothing is installed and no device is turned off here.
#![cfg(windows)]
pub mod helper;
pub mod usb;
use padforge_hide::{Filter, Lists, System};
use std::{
    io,
    path::{Path, PathBuf},
    ptr, thread,
    time::Duration,
};
use windows_sys::Win32::{
    Devices::DeviceAndDriverInstallation::*,
    Foundation::{CloseHandle, GENERIC_READ, HANDLE, INVALID_HANDLE_VALUE},
    Storage::FileSystem::*,
    System::IO::DeviceIoControl,
};
use windows_sys::core::GUID;

/// `CTL_CODE(32769, function, METHOD_BUFFERED, FILE_READ_DATA)`.
const fn code(function: u32) -> u32 {
    (32769 << 16) | (1 << 14) | (function << 2)
}
const PROGRAMS: u32 = 2048;
const DEVICES: u32 = 2050;
const ACTIVE: u32 = 2052;
const INVERSE: u32 = 2054;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
/// Texts ending in zero, one after the other. An empty one ends the list.
fn split(list: &[u16]) -> Vec<String> {
    list.split(|c| *c == 0)
        .take_while(|text| !text.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}
fn join(list: &[String]) -> Vec<u16> {
    let mut all: Vec<u16> = list.iter().flat_map(|text| wide(text)).collect();
    if all.is_empty() {
        all.push(0);
    }
    all.push(0);
    all
}

/// Numbers, where any combination of bits is valid.
trait Plain: Copy {}
impl Plain for u8 {}
impl Plain for u16 {}
impl Plain for u32 {}
/// Asks a driver something. Returns how many bytes came back.
#[allow(unsafe_code)]
fn control<I: Plain, O: Plain>(
    device: HANDLE,
    code: u32,
    input: &[I],
    output: &mut [O],
) -> Option<usize> {
    let mut back = 0;
    // SAFETY: Both slices are valid for their size in bytes and hold only plain numbers. The
    // call ends before they go away, as no device here is opened as overlapped. A handle that
    // is not valid only makes it fail.
    let done = unsafe {
        DeviceIoControl(
            device,
            code,
            input.as_ptr().cast(),
            size_of_val(input) as u32,
            output.as_mut_ptr().cast(),
            size_of_val(output) as u32,
            &mut back,
            ptr::null_mut(),
        )
    };
    (done != 0).then_some(back as usize)
}

/// Open only while it is used, as the driver accepts one program at a time.
struct Control(HANDLE);
impl Drop for Control {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY: The handle is valid and is not used again.
        unsafe { CloseHandle(self.0) };
    }
}
impl Control {
    /// Another program may be using it for a moment, such as the helper.
    fn open() -> Result<Self, &'static str> {
        for _ in 0..20 {
            match Self::try_open() {
                Err("hide_busy") => thread::sleep(Duration::from_millis(25)),
                other => return other,
            }
        }
        Err("hide_busy")
    }
    #[allow(unsafe_code)]
    fn try_open() -> Result<Self, &'static str> {
        let name = wide(r"\\.\HidHide");
        // SAFETY: The name ends in zero and the optional pointers are null.
        let handle = unsafe {
            CreateFileW(
                name.as_ptr(),
                GENERIC_READ,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                ptr::null_mut(),
            )
        };
        if handle != INVALID_HANDLE_VALUE {
            return Ok(Self(handle));
        }
        Err(match io::Error::last_os_error().kind() {
            io::ErrorKind::NotFound => "hide_missing",
            _ => "hide_busy",
        })
    }
    /// Returns how many bytes came back.
    fn call<I: Plain, O: Plain>(
        &self,
        function: u32,
        input: &[I],
        output: &mut [O],
    ) -> Result<usize, &'static str> {
        control(self.0, code(function), input, output).ok_or("hide_refused")
    }
    fn list(&self, function: u32) -> Result<Vec<String>, &'static str> {
        // Without room, it only tells how much is needed. It refuses much more than that.
        let bytes = self.call::<u8, u16>(function, &[], &mut [])?;
        let mut text = vec![0u16; bytes / 2];
        self.call::<u8, u16>(function, &[], &mut text)?;
        Ok(split(&text))
    }
    fn flag(&self, function: u32) -> Result<bool, &'static str> {
        let mut value = [0u8];
        self.call::<u8, u8>(function, &[], &mut value)?;
        Ok(value[0] != 0)
    }
}

#[derive(Default)]
pub struct HidHide;
impl Filter for HidHide {
    fn read(&mut self) -> Result<Lists, &'static str> {
        let control = Control::open()?;
        Ok(Lists {
            programs: control.list(PROGRAMS)?,
            devices: control.list(DEVICES)?,
            active: control.flag(ACTIVE)?,
            inverse: control.flag(INVERSE)?,
        })
    }
    fn set_programs(&mut self, programs: &[String]) -> Result<(), &'static str> {
        let call = Control::open()?.call::<u16, u8>(PROGRAMS + 1, &join(programs), &mut []);
        call.map(|_| ())
    }
    fn set_devices(&mut self, devices: &[String]) -> Result<(), &'static str> {
        let call = Control::open()?.call::<u16, u8>(DEVICES + 1, &join(devices), &mut []);
        call.map(|_| ())
    }
    fn set_active(&mut self, on: bool) -> Result<(), &'static str> {
        let call = Control::open()?.call::<u8, u8>(ACTIVE + 1, &[on.into()], &mut []);
        call.map(|_| ())
    }
}

/// The path as the driver compares it, such as `\Device\HarddiskVolume3\folder\file.exe`.
#[allow(unsafe_code)]
pub fn device_path(program: &Path) -> Option<String> {
    let full = std::path::absolute(program).ok()?;
    let full = full.to_str()?;
    let full = full.strip_prefix(r"\\?\").unwrap_or(full);
    let (drive, rest) = full.split_at_checked(2)?;
    let drive = drive.ends_with(':').then(|| wide(drive))?;
    let mut target = [0u16; 512];
    // SAFETY: The name ends in zero and the buffer is as long as told.
    let length = unsafe { QueryDosDeviceW(drive.as_ptr(), target.as_mut_ptr(), 512) };
    let volume = split(target.get(..length as usize)?).into_iter().next()?;
    Some(volume + rest)
}

/// A real Xbox pad connected by USB.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pad {
    /// What games open. Never its keyboard or mouse, nor the whole device.
    pub parts: Vec<String>,
}

const XNA_CLASS: &str = "{d61ca365-5af4-4486-998b-9db4734c6ca3}";

#[allow(unsafe_code)]
fn devices(filter: &str, flags: u32) -> Option<Vec<String>> {
    let filter = wide(filter);
    let mut length = 0;
    // SAFETY: The filter ends in zero and the length is valid for writing.
    let sized = unsafe { CM_Get_Device_ID_List_SizeW(&mut length, filter.as_ptr(), flags) };
    if sized != CR_SUCCESS {
        return None;
    }
    // A device may arrive between the two calls.
    let mut text = vec![0u16; length as usize + 4096];
    // SAFETY: The buffer is as long as told and the filter ends in zero.
    let read = unsafe {
        CM_Get_Device_ID_ListW(filter.as_ptr(), text.as_mut_ptr(), text.len() as u32, flags)
    };
    (read == CR_SUCCESS).then(|| split(&text))
}
#[allow(unsafe_code)]
fn parent(id: &str) -> Option<String> {
    let id = wide(id);
    let (mut node, mut above) = (0, 0);
    let mut text = [0u16; 256];
    // SAFETY: The text ends in zero, the numbers are valid for writing and the buffer is as
    // long as told. A device that left only makes a call fail.
    let done = unsafe {
        CM_Locate_DevNodeW(&mut node, id.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS
            && CM_Get_Parent(&mut above, node, 0) == CR_SUCCESS
            && CM_Get_Device_IDW(above, text.as_mut_ptr(), 255, 0) == CR_SUCCESS
    };
    done.then(|| split(&text).pop()).flatten()
}
/// For a USB device, the port of the hub it is on.
#[allow(unsafe_code)]
fn number(id: &str) -> Option<u32> {
    let id = wide(id);
    let (mut node, mut value, mut size) = (0, 0u32, 4);
    // SAFETY: The text ends in zero and the value has the four bytes told in the size.
    let done = unsafe {
        CM_Locate_DevNodeW(&mut node, id.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS
            && CM_Get_DevNode_Registry_PropertyW(
                node,
                CM_DRP_ADDRESS,
                ptr::null_mut(),
                (&raw mut value).cast(),
                &mut size,
                0,
            ) == CR_SUCCESS
    };
    (done && size == 4).then_some(value)
}
/// The name to open a device by.
#[allow(unsafe_code)]
fn interface(id: &str, class: &GUID) -> Option<String> {
    let id = wide(id);
    let mut text = [0u16; 1024];
    let flags = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
    // SAFETY: The class and the text ending in zero are valid, and the buffer is as long as
    // told.
    let done = unsafe {
        CM_Get_Device_Interface_ListW(class, id.as_ptr(), text.as_mut_ptr(), 1024, flags)
    };
    (done == CR_SUCCESS).then(|| split(&text).into_iter().next())?
}
/// `VID_3537&PID_10A0` out of an address.
fn model(id: &str) -> Option<&str> {
    let start = id.find("VID_")?;
    let model = id.get(start..start + 17)?;
    model[8..].starts_with("&PID_").then_some(model)
}
/// The game parts of the same model. They get another number each time the pad connects, so
/// the ones from before also count.
fn parts(id: &str, all: &[String]) -> Vec<String> {
    let mut parts = vec![id.to_owned()];
    if let Some(model) = model(id) {
        let game = format!("{model}&IG_");
        parts.extend(all.iter().filter(|d| d.contains(&game)).cloned());
    }
    parts
}
/// Pads made by a driver, such as the virtual ones, do not hang from a USB device.
pub fn pads() -> Result<Vec<Pad>, &'static str> {
    let present = CM_GETIDLIST_FILTER_CLASS | CM_GETIDLIST_FILTER_PRESENT;
    let xbox = devices(XNA_CLASS, present).ok_or("pads_unknown")?;
    let mut all = devices("USB", CM_GETIDLIST_FILTER_ENUMERATOR).ok_or("pads_unknown")?;
    all.extend(devices("HID", CM_GETIDLIST_FILTER_ENUMERATOR).ok_or("pads_unknown")?);
    Ok(xbox
        .iter()
        .filter(|id| parent(id).is_some_and(|above| above.starts_with("USB\\")))
        .map(|id| Pad {
            parts: parts(id, &all),
        })
        .collect())
}

/// What this computer has. `helper` is the program that runs as administrator.
pub struct Windows {
    pub helper: PathBuf,
    pub note: PathBuf,
}
impl System for Windows {
    type Helper = helper::Link;
    fn pads(&mut self) -> Result<Vec<Vec<String>>, &'static str> {
        Ok(pads()?.into_iter().map(|pad| pad.parts).collect())
    }
    fn start(&mut self) -> Result<helper::Link, &'static str> {
        // Another version would not understand this one.
        let installed = padforge_setup::helper_ready(&self.helper)
            .then(|| helper::Link::start_installed(&self.note));
        match installed.flatten() {
            Some(link) => Ok(link),
            None => helper::Link::start(&self.helper, &self.note, true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_keep_their_order_and_end_twice() {
        let list = vec!["ab".to_owned(), "ç".to_owned()];
        assert_eq!(join(&list), [97, 98, 0, 231, 0, 0]);
        assert_eq!(split(&join(&list)), list);
        assert_eq!(join(&[]), [0, 0]);
        assert_eq!(split(&join(&[])), Vec::<String>::new());
        assert_eq!(split(&[]), Vec::<String>::new());
    }
    #[test]
    fn the_codes_are_the_documented_ones() {
        assert_eq!(code(PROGRAMS), 0x8001_6000);
        assert_eq!(code(DEVICES + 1), 0x8001_600C);
    }
    #[test]
    fn only_the_game_parts_of_the_same_model_count() {
        let xbox = r"USB\VID_3537&PID_10A0&MI_00\7&1";
        let all = [
            r"USB\VID_3537&PID_10A0\123",
            r"USB\VID_3537&PID_10A0&MI_01\7&1",
            r"HID\VID_3537&PID_10A0&MI_01&COL01\8&1",
            r"USB\VID_3537&PID_10A0&IG_00\8&1",
            r"HID\VID_3537&PID_10A0&IG_04\9&1",
            r"HID\VID_045E&PID_028E&IG_00\9&1",
        ]
        .map(String::from);
        assert_eq!(parts(xbox, &all), [xbox, &all[3], &all[4]]);
        assert_eq!(parts("USB\\ODD\\1", &all), ["USB\\ODD\\1"]);
        assert_eq!(model("USB\\VID_1"), None);
    }
    #[test]
    fn a_path_is_told_as_the_driver_sees_it() {
        let own = std::env::current_exe().unwrap();
        let path = device_path(&own).unwrap();
        assert!(path.starts_with(r"\Device\"), "{path}");
        assert!(path.ends_with(own.file_name().unwrap().to_str().unwrap()));
        assert_eq!(device_path(Path::new(r"\\server\share\x.exe")), None);
    }
    /// Reads only. Machines without the driver tell so.
    #[test]
    fn the_real_driver_answers_or_is_missing() {
        match HidHide.read() {
            Ok(_) => {}
            Err(reason) => assert!(["hide_missing", "hide_busy"].contains(&reason)),
        }
        for pad in pads().unwrap() {
            assert!(!pad.parts.is_empty());
            assert!(pad.parts.iter().all(|p| !p.contains("&COL")));
        }
    }
}
