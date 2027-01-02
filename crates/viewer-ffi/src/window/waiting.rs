//! A C caller's window whose documents are read by workers: how it hears them, and how long a call waits
//! for one (ADR 11808).
//!
//! No worker calls the caller. The thread that speaks with it rings here, and the window asks for a look
//! ([`Window::interval`]) for as long as it waits for an answer.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use viewer_core::Command;
use viewer_host::Side;
use viewer_host::native_window::NativeWindow as _;

use super::Window;
use crate::settings::Workers;
use crate::status::Status;

/// What a window over workers has beside one that reads for itself.
#[derive(Debug)]
pub(super) struct Bell {
    /// Rung beside everything a worker has said.
    rung: Receiver<()>,
    /// How long a call waits for what comes of it.
    patience: Duration,
}

impl Bell {
    /// The side a window over `workers` opens on, and the bell its workers ring.
    pub(super) fn of(workers: Workers) -> (Side, Self) {
        let (rings, rung) = mpsc::channel();
        let side = Side::Confined {
            wake: Arc::new(move || {
                // The window may be closed already, and then nobody listens.
                let _nobody_listens = rings.send(());
            }),
            machine_faces: workers.machine_faces,
        };
        let patience = workers.patience;
        (side, Self { rung, patience })
    }
}

impl Window {
    /// Whether a worker has still to answer something of this window's.
    #[must_use]
    pub fn waits(&self) -> bool {
        self.state.viewer.waits() || self.state.viewer.owes_an_answer()
    }

    /// Whether a worker has said something since this was last asked.
    pub(super) fn has_rung(&self) -> bool {
        self.bell
            .as_ref()
            .is_some_and(|bell| bell.rung.try_iter().count() > 0)
    }

    /// Hears the workers until they have answered everything, or as long as the caller's patience goes.
    /// What is heard has the window ask for what it draws next, which is waited for too.
    pub(super) fn wait_for_the_worker(&mut self) {
        let began = Instant::now();
        while self.waits() {
            let Some(bell) = &self.bell else {
                return;
            };
            let left = bell.patience.saturating_sub(began.elapsed());
            if left.is_zero() || bell.rung.recv_timeout(left).is_err() {
                return;
            }
            self.takes_in_what_was_said(VecDeque::new());
        }
    }

    /// A worker has said something, which what a caller draws and tells may be made out of.
    pub(super) fn takes_in_what_was_said(&mut self, queue: VecDeque<Command>) {
        self.told_changes = self.told_changes.wrapping_add(1);
        self.drain(queue);
    }

    /// What confines whoever reads the document in front, in one line.
    ///
    /// # Errors
    ///
    /// Those of [`crate::Session::confinement`].
    pub fn confinement(&self) -> Result<String, Status> {
        crate::confining::line(&self.state.viewer)
    }
}
