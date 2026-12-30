//! The list of files GNOME keeps for every program, which GTK reads and writes (ADR 11406). Told of a
//! document only where the person wants their files remembered.

use std::path::{Path, PathBuf};

use gtk4::prelude::*;
use viewer_host::native_window::OnTheDesktop;

/// Tells the desktop's list what `told` says.
pub(crate) fn tell(told: OnTheDesktop) {
    match told {
        OnTheDesktop::Opened(path) => {
            // Once the window has nothing more pressing: this is told as the first page goes up.
            gtk4::glib::idle_add_local_once(move || {
                gtk4::RecentManager::default().add_item(&address(&path));
            });
        }
        OnTheDesktop::Forgotten(paths) => forget(&paths),
    }
}

/// Takes the documents at `paths` out of it.
pub(crate) fn forget(paths: &[PathBuf]) {
    let list = gtk4::RecentManager::default();
    for path in paths {
        // One it does not name is as good as one that was taken out.
        let _ = list.remove_item(&address(path));
    }
}

fn address(path: &Path) -> gtk4::glib::GString {
    gtk4::gio::File::for_path(path).uri()
}
