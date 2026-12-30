//! A console that shows nothing of what is typed, while a password is asked for (ADR 11374).

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Console::{
    CONSOLE_MODE, ENABLE_ECHO_INPUT, ENABLE_LINE_INPUT, ENABLE_PROCESSED_INPUT, GetConsoleMode,
    GetStdHandle, STD_INPUT_HANDLE, SetConsoleMode,
};

use super::{Error, failed};

/// Standard input's console while it shows nothing and hands over every key, Ctrl+C among them; as it
/// was once this is dropped.
#[derive(Debug)]
pub struct QuietConsole {
    /// The console, which the process owns and nobody closes.
    input: HANDLE,
    /// How it was.
    before: CONSOLE_MODE,
}

impl QuietConsole {
    /// Makes the console quiet.
    ///
    /// # Errors
    ///
    /// The [`CallError`](crate::CallError) of the call that failed, which is `GetConsoleMode` where
    /// standard input is no console.
    pub fn new() -> Result<Self, Error> {
        // SAFETY: the call takes no pointer; the handle it answers belongs to the process.
        let input = unsafe { GetStdHandle(STD_INPUT_HANDLE) }.map_err(failed("GetStdHandle"))?;
        let mut before = CONSOLE_MODE::default();
        // SAFETY: the mode is written to a local of its own type.
        unsafe { GetConsoleMode(input, &raw mut before) }.map_err(failed("GetConsoleMode"))?;
        let quiet = CONSOLE_MODE(
            before.0 & !(ENABLE_ECHO_INPUT.0 | ENABLE_LINE_INPUT.0 | ENABLE_PROCESSED_INPUT.0),
        );
        // SAFETY: the call takes a handle and a number.
        unsafe { SetConsoleMode(input, quiet) }.map_err(failed("SetConsoleMode"))?;
        Ok(Self { input, before })
    }
}

impl Drop for QuietConsole {
    fn drop(&mut self) {
        // SAFETY: as above. A console that is gone cannot be given back, and nobody looks at it.
        let _ = unsafe { SetConsoleMode(self.input, self.before) };
    }
}
