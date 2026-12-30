//! What the person changed about a C caller's window, kept for the next one (ADRs 11240 and 11275). What is
//! kept, where and when is `viewer_host::kept_settings`'s; a window opened under a handle that reads no
//! file keeps nothing.

use super::Window;

impl Window {
    /// The inside of the caller's window is `size` now, in points, neither full screen nor maximised.
    pub fn takes_size(&mut self, size: (u32, u32)) {
        self.state.takes_size(size);
    }

    /// The caller's window closes with its inside at `size`, in points, as it is when neither full screen
    /// nor maximised. Why that was not kept is answered, for a caller to say wherever it still can.
    #[must_use]
    pub fn closes_at(&self, size: (u32, u32)) -> Option<String> {
        // On a copy: a window that closes keeps nothing more, and a C caller's handle stays as it is.
        self.state.keeper.clone().closes_at(size)
    }
}
