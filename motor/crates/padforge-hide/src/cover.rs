//! One pad for the game. Hides the real one, makes it reconnect so that every program lets
//! go of it, and gives it back at the end.
use crate::{Filter, Hiding, has};

/// Has the right to restart a port. Gives everything back by itself when this end is gone.
pub trait Helper {
    /// Makes the hidden pads reconnect.
    fn restart(&mut self) -> Result<(), &'static str>;
    /// Undoes what is noted and makes those pads reconnect.
    fn give_back(&mut self) -> Result<(), &'static str>;
    fn alive(&mut self) -> bool;
}
pub trait System {
    type Helper: Helper;
    /// The addresses of each real pad. The first one stays the same while it is on the same
    /// port.
    fn pads(&mut self) -> Result<Vec<Vec<String>>, &'static str>;
    /// May ask the user, and wait for the answer.
    fn start(&mut self) -> Result<Self::Helper, &'static str>;
}

pub struct Cover<S: System, F> {
    system: S,
    hiding: Hiding<F>,
    /// As the filter writes it.
    program: String,
    /// Kept until the end, so that the user is asked only once.
    helper: Option<S::Helper>,
    /// Hidden now.
    known: Vec<String>,
    on: bool,
    /// Something is still noted and could not be undone.
    left: bool,
}
impl<S: System, F: Filter> Cover<S, F> {
    pub fn new(system: S, hiding: Hiding<F>, program: String) -> Self {
        Self {
            system,
            hiding,
            program,
            helper: None,
            known: vec![],
            on: false,
            // An earlier session may have failed.
            left: true,
        }
    }
    /// Hides the only real pad. `connected` tells if a game sees one now. On an error
    /// nothing stays hidden.
    pub fn cover(&mut self, connected: bool) -> Result<(), &'static str> {
        self.recover()?;
        let mut pads = self.system.pads()?;
        if pads.len() > 1 {
            return Err("hide_many");
        }
        if connected && pads.is_empty() {
            return Err("hide_unsupported");
        }
        // Before the user is asked for anything.
        self.hiding.check()?;
        if !self.helper.as_mut().is_some_and(Helper::alive) {
            self.helper = None;
            self.helper = Some(self.system.start()?);
        }
        self.on = true;
        let parts = pads.pop().unwrap_or_default();
        self.hide(parts, connected).inspect_err(|_| {
            let _ = self.uncover();
        })
    }
    fn hide(&mut self, parts: Vec<String>, restart: bool) -> Result<(), &'static str> {
        self.left = true;
        self.hiding.hide(&self.program, &parts)?;
        for part in parts {
            if !has(&self.known, &part) {
                self.known.push(part);
            }
        }
        if restart {
            self.helper.as_mut().ok_or("helper_gone")?.restart()?;
        }
        Ok(())
    }
    /// One look at what is connected. Tells if a pad was made to reconnect. After an error
    /// nothing stays hidden.
    pub fn refresh(&mut self) -> Result<bool, &'static str> {
        if !self.on {
            return self.recover().map(|_| false);
        }
        let pads = self.system.pads()?;
        let alone = pads.len() == 1;
        for parts in pads {
            let Some(first) = parts.first() else {
                continue;
            };
            // Some addresses change each time it connects. A new first one is another port,
            // or a pad that was not there before.
            let new = !has(&self.known, first);
            if (new && !alone) || parts.iter().all(|part| has(&self.known, part)) {
                continue;
            }
            self.hide(parts, new).inspect_err(|_| {
                let _ = self.uncover();
            })?;
            if new {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// The virtual pad must be gone already.
    pub fn uncover(&mut self) -> Result<(), &'static str> {
        if !self.on {
            return Ok(());
        }
        self.on = false;
        self.known.clear();
        let back = match &mut self.helper {
            Some(helper) => helper.give_back(),
            None => Err("helper_gone"),
        };
        // Also when the helper is gone. Whoever let go of the pad sees it again only after
        // the cable is put back.
        self.recover()?;
        back.map_err(|_| "hide_replug")
    }
    /// Lets go of the helper, so that another version can take its place. Not while hiding.
    pub fn release(&mut self) {
        if !self.on {
            self.helper = None;
        }
    }
    /// Undoes what is still noted.
    fn recover(&mut self) -> Result<bool, &'static str> {
        if !self.left {
            return Ok(false);
        }
        let found = match self.hiding.restore() {
            // Removed together with the driver. Nothing is hidden, and nothing can be undone.
            Err("hide_missing") => false,
            other => other.map_err(|_| "hide_stuck")?,
        };
        self.left = false;
        Ok(found)
    }
}
