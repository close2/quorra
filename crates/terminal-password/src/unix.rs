//! The terminal of a Unix system, made quiet by `tcsetattr`.

use rustix::termios::{
    LocalModes, OptionalActions, SpecialCodeIndex, Termios, tcgetattr, tcsetattr,
};

/// Standard input while it shows nothing and hands over every key; as it was once this is dropped.
#[derive(Debug)]
pub(crate) struct Quiet {
    before: Termios,
}

impl Quiet {
    /// Makes the terminal quiet. What was typed before the question is thrown away: it was no answer.
    pub(crate) fn new() -> std::io::Result<Self> {
        let input = rustix::stdio::stdin();
        let before = tcgetattr(input)?;
        let mut quiet = before.clone();
        quiet
            .local_modes
            .remove(LocalModes::ECHO | LocalModes::ECHONL | LocalModes::ICANON | LocalModes::ISIG);
        quiet.special_codes[SpecialCodeIndex::VMIN] = 1;
        quiet.special_codes[SpecialCodeIndex::VTIME] = 0;
        tcsetattr(input, OptionalActions::Flush, &quiet)?;
        Ok(Self { before })
    }

    /// The next byte; `None` at the end of the input.
    #[expect(
        clippy::unused_self,
        reason = "a terminal that shows what is typed is not read, and this is the quiet one"
    )]
    pub(crate) fn next(&mut self) -> std::io::Result<Option<u8>> {
        let mut byte = [0_u8; 1];
        loop {
            match rustix::io::read(rustix::stdio::stdin(), &mut byte) {
                Ok(0) => return Ok(None),
                Ok(_) => return Ok(byte.first().copied()),
                Err(rustix::io::Errno::INTR) => {}
                Err(error) => return Err(error.into()),
            }
        }
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        // not a repair: a terminal that is gone cannot be given back, and nobody looks at it.
        let _ = tcsetattr(rustix::stdio::stdin(), OptionalActions::Now, &self.before);
    }
}
