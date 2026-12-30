//! The settings another window wrote, heard of as it writes them (ADR 11347).
//!
//! Each window of this program is a process of its own, so a change made in one reaches the others by
//! the file both keep. The system is asked to say when something in the settings' folder is put in
//! place, and a thread waits for that word: nothing looks at the clock, so a window that rests costs
//! nothing.

/// Calls `heard` whenever something in `folder` was written, put in place or taken away, until it
/// answers `false`. `folder` need not be there yet.
///
/// Called once page one is up, from a window that keeps settings. On a system other than Linux this
/// asks nothing, and a window has what another changed when it is next started.
///
/// # Errors
///
/// The system's, where it gives no thread.
pub fn watch(
    folder: std::path::PathBuf,
    heard: impl FnMut() -> bool + Send + 'static,
) -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    std::thread::Builder::new()
        .name("settings".to_owned())
        .spawn(move || {
            if let Err(why) = linux::wait(&folder, heard) {
                crate::say!(
                    "note: what another window changes of the settings is not heard here: {why}"
                );
            }
        })?;
    #[cfg(not(target_os = "linux"))]
    let _ = (folder, heard);
    Ok(())
}

#[cfg(target_os = "linux")]
mod linux {
    use std::mem::MaybeUninit;
    use std::path::Path;

    use rustix::fs::inotify::{self, CreateFlags, ReadFlags, WatchFlags};

    /// Room for some events with the longest name a folder can hold.
    const ROOM: usize = 4096;

    /// [`super::watch`]'s thread.
    pub(super) fn wait(
        folder: &Path,
        mut heard: impl FnMut() -> bool,
    ) -> Result<(), rustix::io::Errno> {
        let asked = inotify::init(CreateFlags::CLOEXEC)?;
        let changed = WatchFlags::MOVED_TO | WatchFlags::CLOSE_WRITE | WatchFlags::DELETE;
        // Where nobody has changed a setting yet there is no folder, and the one it will stand in is
        // asked about instead.
        let mut there = inotify::add_watch(&asked, folder, changed).ok();
        let above = match (there, folder.parent()) {
            (None, Some(parent)) => Some(inotify::add_watch(
                &asked,
                parent,
                WatchFlags::CREATE | WatchFlags::MOVED_TO,
            )?),
            _ => None,
        };
        let mut room = [MaybeUninit::<u8>::uninit(); ROOM];
        let mut words = inotify::Reader::new(&asked, &mut room);
        loop {
            let mut news = false;
            loop {
                let word = match words.next() {
                    Ok(word) => word,
                    Err(rustix::io::Errno::INTR) => continue,
                    Err(why) => return Err(why),
                };
                if there == Some(word.wd()) {
                    // The lock beside the files is no settings.
                    news |= word
                        .file_name()
                        .is_some_and(|name| name.to_bytes().ends_with(b".txt"));
                } else if there.is_none() && Some(word.wd()) == above {
                    there = inotify::add_watch(&asked, folder, changed).ok();
                    // Written between the folder's coming and the question about it.
                    news |= there.is_some();
                }
                news |= word.events().contains(ReadFlags::QUEUE_OVERFLOW);
                if words.is_buffer_empty() {
                    break;
                }
            }
            if news && !heard() {
                return Ok(());
            }
        }
    }
}
