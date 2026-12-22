//! The Windows mechanism, read back from inside the worker (ADR 5285).
//!
//! [`crate::lockdown`] is the front door and holds the vocabulary; this is what it calls on
//! Windows. Unlike Linux's filter and macOS's profile, nothing here is *installed* by the worker:
//! Windows lays each layer on at creation, from the process that starts it — the job object's
//! committed-memory ceiling and its limit of one process, win32k's system calls refused, the `AppContainer` with no capability
//! and the restricted token, by `windows-sandbox` (`crate::Connection`'s start). A process cannot
//! give itself an `AppContainer`, and the win32k policy set on a running process was refused once
//! `user32.dll` was loaded (ADR 5157), so the start is the only place they can be had. What the
//! worker does is ask: each layer is read from its own token, its own mitigation policy and its own
//! job before it reads a byte, and the [`Confinement`] it greets with is what the system answered,
//! never what was asked for (ADR 5079).
//!
//! A read that fails reads as the layer missing, which [`Confinement::shortfall`] then names: a
//! worker that cannot tell whether a layer holds does not claim it.

use crate::lockdown::{Confinement, LandlockLevel, SystemCalls, WindowsLayers};

/// The layers this process was created under, each as the system answers for it now.
pub(crate) fn read_back() -> Confinement {
    let layers = WindowsLayers {
        app_container: windows_sandbox::in_app_container().unwrap_or(false),
        win32k_refused: windows_sandbox::win32k_refused().is_ok(),
        restricted_token: windows_sandbox::token_is_restricted().is_ok(),
        sole_process: windows_sandbox::job_admits_no_other_process().unwrap_or(false),
    };
    Confinement {
        landlock: LandlockLevel::Unavailable,
        address_space_limit: windows_sandbox::job_memory_ceiling()
            .ok()
            .flatten()
            .unwrap_or(0),
        system_calls: SystemCalls::Windows(layers),
    }
}
