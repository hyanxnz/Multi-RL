//! Hides pads from other programs and always gives them back. What will change is written
//! to a file first, so that the next start can undo what a failure left behind. Only what
//! was added here is ever removed. No system calls.
mod cover;
pub use cover::{Cover, Helper, System};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

/// What the filter keeps. Shared with every other program that uses it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lists {
    /// Programs that still see the hidden devices.
    pub programs: Vec<String>,
    pub devices: Vec<String>,
    /// Off, nothing is hidden.
    pub active: bool,
    /// The programs of the list are the only ones that do not see.
    pub inverse: bool,
}
pub trait Filter {
    fn read(&mut self) -> Result<Lists, &'static str>;
    fn set_programs(&mut self, programs: &[String]) -> Result<(), &'static str>;
    fn set_devices(&mut self, devices: &[String]) -> Result<(), &'static str>;
    fn set_active(&mut self, on: bool) -> Result<(), &'static str>;
}

/// Only what was not there before.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Note {
    program: Option<String>,
    devices: Vec<String>,
    turned_on: bool,
}

fn allowed(lists: &Lists, note: &Note) -> Result<(), &'static str> {
    if lists.inverse {
        return Err("hide_inverse");
    }
    // Turning it on would also hide what somebody else left in the list.
    let foreign = |d: &String| !has(&note.devices, d);
    if !lists.active && lists.devices.iter().any(foreign) {
        return Err("hide_others");
    }
    Ok(())
}
/// Windows does not tell upper and lower case apart here.
fn has(list: &[String], item: &str) -> bool {
    list.iter().any(|x| x.eq_ignore_ascii_case(item))
}

pub struct Hiding<F> {
    filter: F,
    note: PathBuf,
}
impl<F: Filter> Hiding<F> {
    pub fn new(filter: F, note: PathBuf) -> Self {
        Self { filter, note }
    }
    /// Hides the devices from every program but this one. May be called again with more.
    /// After an error, everything is as it was before the first call.
    pub fn hide(&mut self, program: &str, devices: &[String]) -> Result<(), &'static str> {
        self.add(program, devices).inspect_err(|_| {
            // If this also fails, the file stays for the next start.
            let _ = self.restore();
        })
    }
    fn add(&mut self, program: &str, devices: &[String]) -> Result<(), &'static str> {
        let mut lists = self.filter.read()?;
        let mut note = self.load()?.unwrap_or_default();
        allowed(&lists, &note)?;
        if !has(&lists.programs, program) {
            lists.programs.push(program.into());
            note.program = Some(program.into());
        }
        for device in devices {
            if !has(&lists.devices, device) {
                lists.devices.push(device.clone());
                note.devices.push(device.clone());
            }
        }
        note.turned_on |= !lists.active;
        self.save(&note)?;
        // The program first, so that it never loses the pad.
        self.filter.set_programs(&lists.programs)?;
        self.filter.set_devices(&lists.devices)?;
        self.filter.set_active(true)
    }
    /// Undoes what is noted, by this session or by an earlier one. Tells if there was any.
    pub fn restore(&mut self) -> Result<bool, &'static str> {
        if self.load()?.is_none() {
            return Ok(false);
        }
        self.undo()?;
        fs::remove_file(&self.note).map_err(|_| "note_failed")?;
        Ok(true)
    }
    /// The same, but the note stays, so that it can be done again. Returns the devices.
    pub fn undo(&mut self) -> Result<Vec<String>, &'static str> {
        let Some(note) = self.load()? else {
            return Ok(vec![]);
        };
        let mut lists = self.filter.read()?;
        lists.devices.retain(|d| !has(&note.devices, d));
        self.filter.set_devices(&lists.devices)?;
        // Somebody else may have started to use it meanwhile.
        if note.turned_on && lists.devices.is_empty() {
            self.filter.set_active(false)?;
        }
        if let Some(program) = &note.program {
            lists.programs.retain(|p| !p.eq_ignore_ascii_case(program));
            self.filter.set_programs(&lists.programs)?;
        }
        Ok(note.devices)
    }
    /// Whether hiding would be refused, without changing anything.
    pub fn check(&mut self) -> Result<(), &'static str> {
        let note = self.load()?.unwrap_or_default();
        allowed(&self.filter.read()?, &note)
    }
    fn load(&self) -> Result<Option<Note>, &'static str> {
        match fs::read_to_string(&self.note) {
            Ok(text) => serde_json::from_str(&text)
                .map(Some)
                .map_err(|_| "note_damaged"),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(_) => Err("note_failed"),
        }
    }
    /// Complete or not there at all.
    fn save(&self, note: &Note) -> Result<(), &'static str> {
        let write = |path: &Path| -> std::io::Result<()> {
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder)?;
            }
            let mut file = File::create(path)?;
            file.write_all(&serde_json::to_vec(note)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(path, &self.note)
        };
        write(&self.note.with_extension("new")).map_err(|_| "note_failed")
    }
}
