//! Windows' console, made quiet by its own call.

use std::io::Read as _;

/// Standard input while it shows nothing and hands over every key; as it was once this is dropped.
#[derive(Debug)]
pub(crate) struct Quiet {
    /// Gives the console back when it is dropped.
    _console: windows_sandbox::QuietConsole,
}

impl Quiet {
    /// Makes the console quiet.
    pub(crate) fn new() -> std::io::Result<Self> {
        windows_sandbox::QuietConsole::new()
            .map(|console| Self { _console: console })
            .map_err(std::io::Error::other)
    }

    /// The next byte of the UTF-8 the standard library makes of the keys; `None` at the end.
    #[expect(
        clippy::unused_self,
        reason = "a console that shows what is typed is not read, and this is the quiet one"
    )]
    pub(crate) fn next(&mut self) -> std::io::Result<Option<u8>> {
        let mut byte = [0_u8; 1];
        let read = std::io::stdin().lock().read(&mut byte)?;
        Ok(byte.first().copied().filter(|_| read == 1))
    }
}
