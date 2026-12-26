//! The program that runs as administrator, and how PadForge talks to it: one byte to ask
//! and one to answer, through a pipe that only this computer sees. When the pipe closes, for
//! whatever reason, the helper gives everything back and ends.
use crate::wide;
use padforge_hide::Helper;
use std::{
    ffi::OsStr,
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    ptr, thread,
    time::{Duration, Instant, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::{ERROR_CANCELLED, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT},
    Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
    },
    System::{
        Pipes::{
            CreateNamedPipeW, GetNamedPipeClientProcessId, PIPE_REJECT_REMOTE_CLIENTS,
            PeekNamedPipe,
        },
        Threading::{GetExitCodeProcess, GetProcessId, INFINITE, WaitForSingleObject},
    },
    UI::{
        Shell::{
            SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
            ShellExecuteExW,
        },
        WindowsAndMessaging::SW_HIDE,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Restart,
    GiveBack,
}
const RESTART: u8 = b'r';
const GIVE_BACK: u8 = b'g';
const DONE: u8 = b'y';
const REFUSED: u8 = b'n';
const HELLO: u8 = b'h';

/// The time to start, after the user has already said yes.
const START: Duration = Duration::from_secs(10);
/// Less than the application waits for the output to close.
const ANSWER: Duration = Duration::from_millis(2500);

/// The side of the helper. Returns when the other side is gone, after giving back.
pub fn serve(pipe: &str, mut act: impl FnMut(Ask) -> bool) {
    // Only a pipe, never a file, and the other side may not act as administrator through it.
    if !pipe.starts_with(PREFIX) {
        return;
    }
    let opened = OpenOptions::new()
        .read(true)
        .write(true)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(pipe);
    let Ok(mut line) = opened else {
        return;
    };
    let mut answer = HELLO;
    while line.write_all(&[answer]).is_ok() {
        let mut ask = [0];
        if line.read_exact(&mut ask).is_err() {
            break;
        }
        let done = match ask[0] {
            RESTART => act(Ask::Restart),
            GIVE_BACK => act(Ask::GiveBack),
            _ => false,
        };
        answer = if done { DONE } else { REFUSED };
    }
    act(Ask::GiveBack);
}

const PREFIX: &str = r"\\.\pipe\multi-rl-";

/// The pipe and the note of this user, for the helper that Windows starts without asking.
pub fn own_place() -> Option<(String, PathBuf)> {
    let user = std::env::var("USERNAME").ok()?;
    let note = PathBuf::from(std::env::var_os("APPDATA")?);
    let note = note.join("Multi-RL").join("oculto.json");
    Some((format!("{PREFIX}task-{user}"), note))
}
/// Runs it as administrator until its end and gives its code. Waits while Windows asks the
/// user.
#[allow(unsafe_code)]
pub fn run(program: &Path, arguments: &str) -> Result<i32, &'static str> {
    let process = launch(program.as_os_str(), arguments, true)?;
    let mut code = 0;
    // SAFETY: The handle is open and the number is valid for writing.
    let ended = unsafe {
        WaitForSingleObject(process.as_raw_handle(), INFINITE) == WAIT_OBJECT_0
            && GetExitCodeProcess(process.as_raw_handle(), &mut code) != 0
    };
    ended.then_some(code as i32).ok_or("helper_failed")
}

/// The side of PadForge.
pub struct Link {
    line: File,
    /// Unknown when Windows started it.
    process: Option<OwnedHandle>,
}
impl Link {
    /// The one that was installed, without asking the user.
    pub fn start_installed(note: &Path) -> Option<Self> {
        let (name, own) = own_place()?;
        if own != note {
            return None;
        }
        let line = listen(&name).ok()?;
        if !padforge_setup::start_helper() {
            return None;
        }
        let mut link = Self {
            line,
            process: None,
        };
        (link.answer(START) == Ok(HELLO)).then_some(link)
    }
    /// Waits while Windows asks the user. Not `elevated` only serves to test the rest.
    pub fn start(program: &Path, note: &Path, elevated: bool) -> Result<Self, &'static str> {
        let name = new_name();
        let line = listen(&name)?;
        let note = note.to_str().ok_or("helper_failed")?;
        // Windows does not allow quotes in a path.
        let arguments = format!("\"{name}\" \"{note}\"");
        let process = launch(program.as_os_str(), &arguments, elevated)?;
        let mut link = Self {
            line,
            process: Some(process),
        };
        if link.answer(START) != Ok(HELLO) || !link.expected() {
            return Err("helper_failed");
        }
        Ok(link)
    }
    /// Whoever answered is the program that was started.
    #[allow(unsafe_code)]
    fn expected(&self) -> bool {
        let Some(process) = &self.process else {
            return false;
        };
        let mut client = 0;
        // SAFETY: Both handles are open and the number is valid for writing.
        unsafe {
            GetNamedPipeClientProcessId(self.line.as_raw_handle(), &mut client) != 0
                && client == GetProcessId(process.as_raw_handle())
        }
    }
    /// How many bytes wait to be read. `None` before the other side comes, or after it left.
    #[allow(unsafe_code)]
    fn waiting(&self) -> Option<u32> {
        let mut count = 0;
        // SAFETY: The handle is open, the number is valid for writing and the rest is null.
        let known = unsafe {
            PeekNamedPipe(
                self.line.as_raw_handle(),
                ptr::null_mut(),
                0,
                ptr::null_mut(),
                &mut count,
                ptr::null_mut(),
            )
        };
        (known != 0).then_some(count)
    }
    #[allow(unsafe_code)]
    fn running(&self) -> bool {
        self.process.as_ref().is_none_or(|process| {
            // SAFETY: The handle is open. Does not wait.
            unsafe { WaitForSingleObject(process.as_raw_handle(), 0) == WAIT_TIMEOUT }
        })
    }
    /// Never waits for longer than the limit, even if the other side is stuck.
    fn answer(&mut self, limit: Duration) -> Result<u8, &'static str> {
        let start = Instant::now();
        while self.waiting().unwrap_or(0) == 0 {
            if !self.running() || start.elapsed() > limit {
                return Err("helper_gone");
            }
            thread::sleep(Duration::from_millis(2));
        }
        let mut answer = [0];
        let read = self.line.read_exact(&mut answer);
        read.map(|()| answer[0]).map_err(|_| "helper_gone")
    }
    fn ask(&mut self, what: u8) -> Result<(), &'static str> {
        // A late answer would be taken for the answer to this.
        while self.waiting().is_some_and(|count| count > 0) {
            self.answer(ANSWER)?;
        }
        self.line.write_all(&[what]).map_err(|_| "helper_gone")?;
        match self.answer(ANSWER)? {
            DONE => Ok(()),
            _ => Err("hide_failed"),
        }
    }
}
impl Helper for Link {
    fn restart(&mut self) -> Result<(), &'static str> {
        self.ask(RESTART)
    }
    fn give_back(&mut self) -> Result<(), &'static str> {
        self.ask(GIVE_BACK)
    }
    fn alive(&mut self) -> bool {
        self.running() && self.waiting().is_some()
    }
}

fn new_name() -> String {
    let now = UNIX_EPOCH.elapsed().map_or(0, |time| time.as_nanos());
    format!("{PREFIX}{}-{now}", std::process::id())
}
#[allow(unsafe_code)]
fn listen(name: &str) -> Result<File, &'static str> {
    let wide_name = wide(name);
    // SAFETY: The name ends in zero and the default security is asked for with a null.
    let pipe = unsafe {
        CreateNamedPipeW(
            wide_name.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_REJECT_REMOTE_CLIENTS,
            1,
            16,
            16,
            0,
            ptr::null(),
        )
    };
    if pipe == INVALID_HANDLE_VALUE {
        return Err("helper_failed");
    }
    // SAFETY: Just created, and nobody else closes it.
    Ok(unsafe { File::from_raw_handle(pipe) })
}
#[allow(unsafe_code)]
fn launch(program: &OsStr, arguments: &str, elevated: bool) -> Result<OwnedHandle, &'static str> {
    let program = wide(program.to_str().ok_or("helper_failed")?);
    let arguments = wide(arguments);
    let verb = wide(if elevated { "runas" } else { "open" });
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: verb.as_ptr(),
        lpFile: program.as_ptr(),
        lpParameters: arguments.as_ptr(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    // SAFETY: The size is right and every text ends in zero and outlives the call.
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        let code = io::Error::last_os_error().raw_os_error();
        return Err(match code {
            Some(code) if code == ERROR_CANCELLED as i32 => "helper_denied",
            _ => "helper_failed",
        });
    }
    if info.hProcess.is_null() {
        return Err("helper_failed");
    }
    // SAFETY: Asked for in the mask, so it is ours to close.
    Ok(unsafe { OwnedHandle::from_raw_handle(info.hProcess) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    /// This same process on both ends.
    fn link(line: File) -> Link {
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        };
        let rights = PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
        #[allow(unsafe_code)]
        // SAFETY: Only opens this process. Closed by the owner.
        let process =
            unsafe { OwnedHandle::from_raw_handle(OpenProcess(rights, 0, std::process::id())) };
        Link {
            line,
            process: Some(process),
        }
    }
    #[test]
    fn asks_are_answered_and_the_end_gives_back() {
        let name = new_name();
        let line = listen(&name).unwrap();
        let mut link = link(line);
        assert!(!link.alive());
        let (sent, asked) = channel();
        let helper = thread::spawn(move || {
            serve(&name, |ask| {
                sent.send(ask).unwrap();
                ask == Ask::Restart
            })
        });
        assert_eq!(link.answer(START), Ok(HELLO));
        assert!(link.expected() && link.alive());
        assert_eq!(link.restart(), Ok(()));
        assert_eq!(link.give_back(), Err("hide_failed"));
        assert_eq!(link.restart(), Ok(()));
        drop(link);
        helper.join().unwrap();
        use Ask::*;
        let all: Vec<_> = asked.iter().collect();
        assert_eq!(all, [Restart, GiveBack, Restart, GiveBack]);
    }
    #[test]
    fn a_helper_that_leaves_is_noticed() {
        let name = new_name();
        let line = listen(&name).unwrap();
        let mut link = link(line);
        let other = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&name)
            .unwrap();
        // Only one may ever come.
        assert!(OpenOptions::new().read(true).open(&name).is_err());
        assert!(link.alive());
        drop(other);
        assert!(!link.alive());
        assert!(link.restart().is_err());
    }
    #[test]
    fn a_stuck_helper_does_not_hold_the_application() {
        let name = new_name();
        let line = listen(&name).unwrap();
        let mut link = link(line);
        let mut other = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&name)
            .unwrap();
        let start = Instant::now();
        assert_eq!(link.restart(), Err("helper_gone"));
        assert!(start.elapsed() < Duration::from_secs(3));
        // The late answer is not taken for the next one.
        other.write_all(&[DONE]).unwrap();
        let answer = thread::spawn(move || {
            let mut asks = [0; 2];
            other.read_exact(&mut asks).unwrap();
            other.write_all(&[REFUSED]).unwrap();
            thread::sleep(Duration::from_millis(100));
        });
        assert_eq!(link.restart(), Err("hide_failed"));
        answer.join().unwrap();
    }
    #[test]
    fn only_a_pipe_of_padforge_is_opened() {
        serve(r"C:\Windows\win.ini", |_| panic!("nothing to do"));
        serve(r"\\.\pipe\multi-rl-none", |_| panic!("nobody there"));
        let missing = Path::new(r"C:\none\multi-rl-ajudante.exe");
        let failed = Link::start(missing, Path::new("note"), false).err();
        assert_eq!(failed, Some("helper_failed"));
    }
}
