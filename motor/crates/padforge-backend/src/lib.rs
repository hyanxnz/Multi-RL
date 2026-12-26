//! Input contract. Device discovery is separate from opening a session.
use padforge_types::{Capabilities, DeviceId, RawReport, Source};

#[cfg(feature = "simulation")]
pub mod simulation;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputError {
    Win32(u32),
    AlreadyOpen,
    Closed,
    Disconnected,
    /// Connected, but the source has not produced a first reading yet.
    NotReady,
    Unsupported,
    SessionExhausted,
}

pub trait InputBackend {
    /// Backend-local discovery token. Not the session ID.
    type Token: Copy;

    fn source(&self) -> Source;
    fn detect(&self) -> Result<Vec<Self::Token>, InputError>;
    fn open(&mut self, token: Self::Token) -> Result<DeviceId, InputError>;
    fn capabilities(&self) -> Result<Capabilities, InputError>;
    fn read(&mut self) -> Result<RawReport, InputError>;
    fn rumble(&mut self, _low: u16, _high: u16) -> Result<(), InputError> {
        Err(InputError::Unsupported)
    }
    /// Idempotent even after a disconnect.
    fn close(&mut self);
}
