//! From PadForge. What the engine needs besides itself: two public drivers and the helper that runs as
//! administrator. The files are downloaded without any special right. The part that runs as
//! administrator only accepts exactly the files known here.
#![cfg(windows)]
use std::{
    env, fs,
    io::Write,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    ptr, slice, thread,
    time::Duration,
};
use windows_sys::Win32::{
    Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash},
    System::Com::CoTaskMemFree,
    UI::Shell::{FOLDERID_ProgramFiles, FOLDERID_System, SHGetKnownFolderPath},
};
use windows_sys::core::GUID;

pub struct Driver {
    pub name: &'static str,
    /// What Windows loads. Its presence tells that the driver is installed.
    system_file: &'static str,
    pub url: &'static str,
    file: &'static str,
    pub size: u64,
    sha256: [u8; 32],
}
/// The current public versions, from their own releases. The sums are the ones published in
/// the catalog of winget.
pub const DRIVERS: [Driver; 2] = [
    Driver {
        name: "ViGEmBus",
        system_file: "ViGEmBus.sys",
        url: "https://github.com/nefarius/ViGEmBus/releases/download/v1.22.0/ViGEmBus_1.22.0_x64_x86_arm64.exe",
        file: "ViGEmBus.exe",
        size: 6_278_576,
        sha256: hex("89220a7865076b342892f98865f3499fb7c4cfd673159e89d352c360fd014c6a"),
    },
    Driver {
        name: "HidHide",
        system_file: "HidHide.sys",
        url: "https://github.com/nefarius/HidHide/releases/download/v1.5.230.0/HidHide_1.5.230_x64.exe",
        file: "HidHide.exe",
        size: 8_078_016,
        sha256: hex("f4bbbcb82e6258641b887c74bc81c4c5f66e4aa811808dfc304347687b7605f6"),
    },
];
const fn hex(text: &str) -> [u8; 32] {
    const fn digit(c: u8) -> u8 {
        if c >= b'a' { c - b'a' + 10 } else { c - b'0' }
    }
    let text = text.as_bytes();
    let mut sum = [0; 32];
    let mut i = 0;
    while i < 32 {
        sum[i] = digit(text[2 * i]) * 16 + digit(text[2 * i + 1]);
        i += 1;
    }
    sum
}
/// No window appears for the programs of Windows used here.
const HIDDEN: u32 = 0x0800_0000;
pub const TASK: &str = r"\Multi-RL\Ajudante";
const HELPER: &str = "multi-rl-ajudante.exe";

#[allow(unsafe_code)]
fn known(folder: &GUID) -> Option<PathBuf> {
    let mut text = ptr::null_mut();
    // SAFETY: The identifier and the place for the pointer are valid.
    let result = unsafe { SHGetKnownFolderPath(folder, 0, ptr::null_mut(), &mut text) };
    // SAFETY: On success it is a text ending in zero. It is freed once, also after a failure,
    // as the documentation asks.
    let path = unsafe {
        let path = (result == 0 && !text.is_null()).then(|| {
            let length = (0..).take_while(|i| *text.add(*i) != 0).count();
            String::from_utf16(slice::from_raw_parts(text, length)).ok()
        });
        CoTaskMemFree(text.cast());
        path
    };
    path.flatten().map(PathBuf::from)
}
#[allow(unsafe_code)]
fn sum(data: &[u8]) -> Option<[u8; 32]> {
    let mut sum = [0; 32];
    let length = u32::try_from(data.len()).ok()?;
    // SAFETY: Both buffers are as long as told, and the algorithm needs no secret.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            ptr::null(),
            0,
            data.as_ptr(),
            length,
            sum.as_mut_ptr(),
            32,
        )
    };
    (status == 0).then_some(sum)
}
impl Driver {
    pub fn installed(&self) -> bool {
        known(&FOLDERID_System)
            .is_some_and(|system| system.join("drivers").join(self.system_file).exists())
    }
    /// Only the expected file, whole.
    fn read(&self, folder: &Path) -> Option<Vec<u8>> {
        let path = folder.join(self.file);
        if fs::metadata(&path).ok()?.len() != self.size {
            return None;
        }
        let data = fs::read(path).ok()?;
        (sum(&data)? == self.sha256).then_some(data)
    }
}

/// Where only administrators can write.
fn place() -> Option<PathBuf> {
    Some(known(&FOLDERID_ProgramFiles)?.join("Multi-RL Ajudante"))
}
/// The helper that starts without asking, if it is the same as the one of this version.
pub fn helper_ready(own: &Path) -> bool {
    let installed = place().and_then(|place| fs::read(place.join(HELPER)).ok());
    installed.is_some() && installed == fs::read(own).ok()
}
/// Starts it as administrator, without asking. It was allowed when it was installed.
pub fn start_helper() -> bool {
    system("schtasks.exe")
        .and_then(|mut command| command.args(["/run", "/tn", TASK]).status().ok())
        .is_some_and(|status| status.success())
}

fn system(program: &str) -> Option<Command> {
    let mut command = Command::new(known(&FOLDERID_System)?.join(program));
    command
        .creation_flags(HIDDEN)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Some(command)
}
/// Ends the download when the application no longer waits for it.
struct Download(Child);
impl Drop for Download {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
/// Gets what is missing, telling how much of the whole is done, from 0 to 100.
pub fn download(
    folder: &Path,
    drivers: &[&Driver],
    mut progress: impl FnMut(u8),
) -> Result<(), &'static str> {
    fs::create_dir_all(folder).map_err(|_| "setup_disk")?;
    let total: u64 = drivers.iter().map(|driver| driver.size).sum();
    let mut before = 0;
    for driver in drivers {
        if driver.read(folder).is_none() {
            let path = folder.join(driver.file);
            // Comes with Windows since 2018. Only secure addresses, also after a redirect.
            let mut curl = system("curl.exe").ok_or("setup_download")?;
            curl.args(["--fail", "--location", "--silent", "--max-redirs", "5"])
                .args(["--proto", "=https", "--proto-redir", "=https"])
                .args([
                    "--connect-timeout",
                    "15",
                    "--speed-limit",
                    "1",
                    "--speed-time",
                    "30",
                ])
                .args(["--retry", "2", "--max-filesize", &driver.size.to_string()])
                .arg("--output")
                .arg(&path)
                .arg(driver.url);
            let mut child = Download(curl.spawn().map_err(|_| "setup_download")?);
            let status = loop {
                if let Some(status) = child.0.try_wait().map_err(|_| "setup_download")? {
                    break status;
                }
                let now = fs::metadata(&path).map_or(0, |file| file.len());
                progress(((before + now.min(driver.size)) * 100 / total.max(1)) as u8);
                thread::sleep(Duration::from_millis(150));
            };
            if !status.success() {
                return Err("setup_download");
            }
            if driver.read(folder).is_none() {
                let _ = fs::remove_file(path);
                return Err("setup_changed");
            }
        }
        before += driver.size;
        progress((before * 100 / total.max(1)) as u8);
    }
    Ok(())
}

/// How the part that ran as administrator tells its result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// Works after Windows restarts.
    Restart,
    /// A file is not the expected one.
    Changed,
    Driver,
    Helper,
}
impl Outcome {
    const ALL: [Self; 5] = [
        Self::Done,
        Self::Restart,
        Self::Changed,
        Self::Driver,
        Self::Helper,
    ];
    /// Other codes come from Windows, when the program did not get to its end.
    pub fn code(self) -> i32 {
        match self {
            Self::Done => 0,
            Self::Restart => 60,
            Self::Changed => 61,
            Self::Driver => 62,
            Self::Helper => 63,
        }
    }
    pub fn from_code(code: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.code() == code)
    }
}

/// As administrator. Installs the drivers that are missing, from the files in the folder,
/// and then the helper. Drivers that are already there stay as they are.
pub fn install(folder: &Path) -> Outcome {
    let missing: Vec<_> = DRIVERS
        .iter()
        .filter(|driver| !driver.installed())
        .collect();
    // All of them, before anything changes.
    let mut files = vec![];
    for driver in missing {
        match driver.read(folder) {
            Some(data) => files.push((driver, data)),
            None => return Outcome::Changed,
        }
    }
    let Some(place) = place() else {
        return Outcome::Helper;
    };
    if fs::create_dir_all(&place).is_err() {
        return Outcome::Helper;
    }
    let mut restart = false;
    for (driver, data) in files {
        // From memory to where nobody else can change it between the check and the start.
        let path = place.join(driver.file);
        let code = run(&path, &data);
        let _ = fs::remove_file(&path);
        match code {
            Some(0) if driver.name != "HidHide" => {}
            // Asked for by its author, whatever the code. 3010 and 1641 ask for it.
            Some(0 | 3010 | 1641) => restart = true,
            _ => return Outcome::Driver,
        }
        if !driver.installed() {
            return Outcome::Driver;
        }
    }
    match (register(&place), restart) {
        (None, _) => Outcome::Helper,
        (_, true) => Outcome::Restart,
        _ => Outcome::Done,
    }
}
fn run(path: &Path, data: &[u8]) -> Option<i32> {
    let mut file = fs::File::create(path).ok()?;
    file.write_all(data).ok()?;
    drop(file);
    // The options its authors give for an installation without questions.
    let options = ["/exenoui", "/qn", "/norestart"];
    let status = Command::new(path).args(options).status().ok()?;
    status.code()
}
fn register(place: &Path) -> Option<()> {
    let helper = place.join(HELPER);
    let own = env::current_exe().ok()?;
    fs::write(&helper, fs::read(own).ok()?).ok()?;
    let user = format!(
        "{}\\{}",
        env::var("USERDOMAIN").ok()?,
        env::var("USERNAME").ok()?
    );
    let xml = place.join("task.xml");
    let text = task(&user, helper.to_str()?);
    let text = [0xFEFF].into_iter().chain(text.encode_utf16());
    let bytes: Vec<u8> = text.flat_map(u16::to_le_bytes).collect();
    fs::write(&xml, bytes).ok()?;
    let mut create = system("schtasks.exe")?;
    let created = create
        .args(["/create", "/f", "/tn", TASK, "/xml"])
        .arg(&xml)
        .status();
    let _ = fs::remove_file(&xml);
    created.ok()?.success().then_some(())
}
fn task(user: &str, helper: &str) -> String {
    let safe = |text: &str| {
        let text = text.replace('&', "&amp;").replace('<', "&lt;");
        text.replace('>', "&gt;")
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>Multi-RL: hides the physical controller while the virtual one is on.</Description></RegistrationInfo>
<Principals><Principal id="Author"><UserId>{}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>5</Priority></Settings>
<Actions Context="Author"><Exec><Command>"{}"</Command><Arguments>task</Arguments></Exec></Actions>
</Task>"#,
        safe(user),
        safe(helper)
    )
}
/// As administrator. Removes the helper. The drivers stay, as other programs may use them.
pub fn remove() -> Outcome {
    if let Some(mut delete) = system("schtasks.exe") {
        // Fails when it is already gone.
        let _ = delete.args(["/delete", "/f", "/tn", TASK]).status();
    }
    let Some(place) = place() else {
        return Outcome::Helper;
    };
    // One by one: only what was put there. The folder only leaves when empty.
    let files = DRIVERS.iter().map(|driver| driver.file);
    for file in files.chain([HELPER, "task.xml"]) {
        let _ = fs::remove_file(place.join(file));
    }
    let _ = fs::remove_dir(&place);
    if place.exists() {
        Outcome::Helper
    } else {
        Outcome::Done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sum_is_the_known_one() {
        let empty = hex("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sum(b""), Some(empty));
        let abc = hex("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sum(b"abc"), Some(abc));
    }
    #[test]
    fn only_the_exact_file_is_accepted() {
        let folder = env::temp_dir().join(format!("padforge-setup-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let driver = Driver {
            name: "x",
            system_file: "none-of-this.sys",
            url: "https://127.0.0.1:1/x",
            file: "x.exe",
            size: 3,
            sha256: sum(b"abc").unwrap(),
        };
        assert!(!driver.installed());
        assert!(driver.read(&folder).is_none());
        for (data, good) in [(b"abd".as_slice(), false), (b"abcd", false), (b"abc", true)] {
            fs::write(folder.join("x.exe"), data).unwrap();
            assert_eq!(driver.read(&folder).is_some(), good);
        }
        // Already there, so nothing is asked from the network.
        let mut seen = vec![];
        download(&folder, &[&driver], |p| seen.push(p)).unwrap();
        assert_eq!(seen, [100]);
        fs::remove_file(folder.join("x.exe")).unwrap();
        let failed = download(&folder, &[&driver], |_| {});
        assert_eq!(failed, Err("setup_download"));
        fs::remove_dir_all(&folder).unwrap();
    }
    #[test]
    fn the_result_survives_the_way_back() {
        for one in Outcome::ALL {
            assert_eq!(Outcome::from_code(one.code()), Some(one));
        }
        assert_eq!(Outcome::from_code(1), None);
    }
    #[test]
    fn names_with_symbols_do_not_break_the_task() {
        let text = task(r"PC\A&B <x>", r"C:\Program Files\Multi-RL Ajudante\h.exe");
        assert!(text.contains(r"<UserId>PC\A&amp;B &lt;x&gt;</UserId>"));
        assert!(text.contains(r#"<Command>"C:\Program Files\Multi-RL Ajudante\h.exe"</Command>"#));
    }
    #[test]
    fn windows_tells_its_folders() {
        assert!(
            known(&FOLDERID_System)
                .unwrap()
                .join("schtasks.exe")
                .exists()
        );
        assert!(place().unwrap().ends_with("Multi-RL Ajudante"));
        assert!(!helper_ready(Path::new(r"C:\none.exe")));
    }
}
