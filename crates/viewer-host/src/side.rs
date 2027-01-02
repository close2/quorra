//! Which process reads the documents of a window, which is settled before its first one opens.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use viewer_core::Event;
use viewer_seat::Seat;

use crate::policy::{CONFINED, NO_MACHINE_FONTS};

/// Who reads a window's documents. Settled once, by whoever starts the window: nothing in the window asks
/// it again, and one whose worker is missing says so rather than read the document itself
/// (`doc/questions/A2871`).
#[derive(Clone, Default)]
pub enum Side {
    /// This process.
    #[default]
    Here,
    /// A worker for each document, confined ([`Seat::confined`]).
    Confined {
        /// Asks the window's loop to come round and hear what a worker has said
        /// ([`crate::native_window::NativeWindow::hear_the_viewer`]). Called on another thread.
        wake: Arc<dyn Fn() + Send + Sync>,
        /// Whether the workers are lent the faces of this machine for the fonts a document does not carry.
        machine_faces: bool,
    },
}

impl std::fmt::Debug for Side {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Here => formatter.write_str("Here"),
            Self::Confined { machine_faces, .. } => formatter
                .debug_struct("Confined")
                .field("machine_faces", machine_faces)
                .finish_non_exhaustive(),
        }
    }
}

/// Two are the same where the same was asked for: whose loop is woken is not part of that.
impl PartialEq for Side {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Here, Self::Here) => true,
            (
                Self::Confined { machine_faces, .. },
                Self::Confined {
                    machine_faces: theirs,
                    ..
                },
            ) => machine_faces == theirs,
            _ => false,
        }
    }
}

impl Eq for Side {}

/// A seat, and where whoever holds it waits for what it has not said yet: the thread that opens a
/// window's first document, which has no loop to be woken.
#[derive(Debug)]
pub(crate) struct Waited {
    /// The viewer.
    pub(crate) viewer: Seat,
    /// Rung beside each wake of the window.
    rung: Option<Receiver<()>>,
}

impl Side {
    /// A viewer with nothing open for a window of `extent`.
    #[must_use]
    pub fn viewer(&self, extent: (u32, u32)) -> Seat {
        match self {
            Self::Here => crate::loading::viewer(extent),
            Self::Confined {
                wake,
                machine_faces,
            } => {
                let wake = Arc::clone(wake);
                confined(extent, *machine_faces, move || wake())
            }
        }
    }

    /// The same, for a thread that waits for it ([`Waited::hears`]).
    pub(crate) fn waited(&self, extent: (u32, u32)) -> Waited {
        match self {
            Self::Here => Waited {
                viewer: self.viewer(extent),
                rung: None,
            },
            Self::Confined {
                wake,
                machine_faces,
            } => {
                let (rings, rung) = mpsc::channel();
                let wake = Arc::clone(wake);
                let viewer = confined(extent, *machine_faces, move || {
                    // Once the document is the window's nobody waits at the other end.
                    let _nobody_waits = rings.send(());
                    wake();
                });
                Waited {
                    viewer,
                    rung: Some(rung),
                }
            }
        }
    }
}

impl Waited {
    /// Waits until the viewer has answered everything it was sent, or never will, and returns what it
    /// said. At once, of one that answers as it is asked.
    pub(crate) fn hears(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        let Some(rung) = &self.rung else {
            return events;
        };
        while (self.viewer.waits() || self.viewer.owes_an_answer()) && rung.recv().is_ok() {
            events.extend(self.viewer.hear());
        }
        events
    }

    /// What `asks` comes to once the viewer has answered every question it puts, or never will; `events` get
    /// what is heard meanwhile.
    pub(crate) fn settled<T>(&mut self, asks: impl Fn(&Seat) -> T, events: &mut Vec<Event>) -> T {
        loop {
            let asked = asks(&self.viewer);
            if !self.viewer.waits() && !self.viewer.owes_an_answer() {
                return asked;
            }
            events.extend(self.hears());
        }
    }
}

/// The words of a command line that have another window's documents read by whom `viewer`'s are.
#[must_use]
pub fn words(viewer: &Seat) -> &'static [&'static str] {
    match viewer {
        Seat::Here(_) => &[],
        Seat::Confined(_) if viewer.lends_machine_faces() => &[CONFINED],
        Seat::Confined(_) => &[CONFINED, NO_MACHINE_FONTS],
    }
}

/// A seat whose documents are read by confined workers.
fn confined(extent: (u32, u32), machine_faces: bool, wake: impl Fn() + Send + 'static) -> Seat {
    let mut viewer = Seat::confined(extent.0, extent.1, 1.0, wake);
    if machine_faces {
        viewer.lend_machine_faces();
    }
    viewer
}
