//! Device sections: when this crate begins and ends work on the graphics device, said to a hook
//! a host or a harness installs (the caller's ADR 2664).
//!
//! A machine whose graphics adapter is shared between processes — two test suites, a gate and a
//! neighbour's measurement — needs each process to hold the adapter only while it is actually
//! using it. What that span is is known only here, where the device is brought up, each frame is
//! submitted and waited for, and the device is let go. This module is the seam: a [`SectionHook`]
//! installed once per process is told [`SectionHook::begin`] and [`SectionHook::end`] around
//!
//! - **bring-up** ([`DeviceWork::BringUp`]): from the moment the adapter is chosen until the
//!   constructor returns — `request_device`, the samplers and query sets, the warm-up thread's
//!   start. Adapter enumeration runs before it, because the adapter's type is what lets a hook
//!   tell a hardware adapter from a processor's;
//! - **each frame** ([`DeviceWork::Frame`]): a public call that records, submits and, where the
//!   target is read back or presented, waits — [`Device::render`](crate::Device::render) and its
//!   siblings, [`Device::submit`](crate::Device::submit) and [`Device::collect`](crate::Device::collect)
//!   each on its own, and [`Presenter::present`](crate::Presenter::present);
//! - **an upload** ([`DeviceWork::Upload`]): a resident resource written to the device outside a
//!   frame;
//! - **the device's whole life** ([`DeviceWork::Lifetime`]): from the adapter's choice until the
//!   device is dropped, around every section above. Device memory is allocated and freed anywhere in
//!   that span — a buffer made while a frame is encoded, a pipeline compiled on the warm-up thread,
//!   everything released at the drop — and on a card whose processor-visible window is small, an
//!   allocation that evicts another process's buffers while that process's job is in flight has
//!   been measured to corrupt the job and to hang the card (the caller's ADR 2675). A hook that
//!   serialises processes on a shared card needs this span; a hook that only measures work may
//!   ignore it.
//!
//! **The lifetime section ends when the last thing holding the device's memory lets go**, not when
//! the [`Device`](crate::Device) value does. A host keeps textures, retained scenes and kept
//! passes beside the device — in the same struct, on another thread, in a channel between the
//! two — and Rust frees a struct's fields in declaration order, so a section that ended with the
//! device would end before whatever a host happened to declare after it (the caller's ADR 4313).
//! The device therefore shares its section: [`Device::in_section`](crate::Device::in_section)
//! wraps a value in an [`InSection`], which releases the value and only then its share, and the
//! section ends at the last share's release. Where a host declares its fields stops mattering.
//!
//! The warm-up thread's pipeline compiles are not a section of their own: they are the driver's
//! compiler on a processor and submit nothing, and the shader memory they allocate is inside the
//! device's lifetime section.
//!
//! **Nobody installs a hook in a shipped host**, and with none installed a section is one atomic
//! load of an empty [`OnceLock`]: the launch path pays nothing for the seam's existence (the
//! caller's CLAUDE.md principle 2). The hook is what a test or a gate installs; the lock it takes,
//! and the file that lock is on, are the harness's and never this crate's, because a machine path
//! has no place in a library (the caller's ADR 2656).
//!
//! **Sections may nest and may overlap across threads** — a harness holds an outer section around
//! a whole timed sequence and every frame inside it opens one of its own; a host's device thread
//! renders while another thread uploads. A hook that serialises against other processes counts its
//! holders rather than locking twice.

use std::sync::{Arc, OnceLock};

/// What a section is for, so that a hook that reports its holds can say what each one was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceWork {
    /// A device's construction, from the adapter's choice to the constructor's return.
    BringUp,
    /// One frame's recording, submission and, where the caller waits for it, completion.
    Frame,
    /// A resident resource written to the device outside a frame.
    Upload,
    /// A device's whole existence, from the adapter's choice until the device is dropped; every
    /// other section of the device is inside it. Unlike the others it may end on another thread
    /// than it began on, because a device may be dropped wherever its owner lets it go.
    Lifetime,
}

/// One section, as a hook is told of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    /// What the section is for.
    pub work: DeviceWork,
    /// The kind of adapter the device is on. [`wgpu::DeviceType::Cpu`] is a processor drawing
    /// for a software driver (lavapipe, llvmpipe, WARP), which shares no adapter with anybody.
    pub device_type: wgpu::DeviceType,
}

/// What a host or a harness installs to be told when device work begins and ends.
///
/// `begin` may block — a hook that waits for another process's hold does so here — and `end` is
/// called exactly once for every `begin`, including when the section's work returned an error or
/// unwound; on the same thread, except for a [`DeviceWork::Lifetime`] section.
pub trait SectionHook: Send + Sync {
    /// Device work described by `section` is about to start.
    fn begin(&self, section: Section);
    /// The device work `begin` was told of has finished.
    fn end(&self, section: Section);
}

static HOOK: OnceLock<Box<dyn SectionHook>> = OnceLock::new();

/// Installs the process's hook. One per process, for the process's lifetime: a hook that could be
/// swapped mid-section would be told an `end` it never had a `begin` for.
///
/// # Errors
///
/// Returns the hook back when one is installed already.
pub fn install_section_hook(hook: Box<dyn SectionHook>) -> Result<(), Box<dyn SectionHook>> {
    HOOK.set(hook)
}

/// Whether a hook is installed, for a harness that installs its own only where nobody else has.
#[must_use]
pub fn section_hook_installed() -> bool {
    HOOK.get().is_some()
}

/// A section in progress: `begin` was called when it was made, and `end` is called when it drops.
pub(crate) struct Open {
    hook: Option<&'static dyn SectionHook>,
    section: Section,
}

impl Open {
    /// Tells the installed hook, if any, that `work` on an adapter of `device_type` begins.
    pub(crate) fn begin(work: DeviceWork, device_type: wgpu::DeviceType) -> Self {
        let section = Section { work, device_type };
        let hook = HOOK.get().map(Box::as_ref);
        if let Some(hook) = hook {
            hook.begin(section);
        }
        Self { hook, section }
    }
}

impl std::fmt::Debug for Open {
    // The hook is a trait object with no `Debug` of its own; whether one was told is what a
    // reader of a device's debug output can use.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Open")
            .field("section", &self.section)
            .field("hooked", &self.hook.is_some())
            .finish()
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        if let Some(hook) = self.hook {
            hook.end(self.section);
        }
    }
}

/// A value that holds memory on a device, kept inside that device's lifetime section: the section
/// does not end until this is dropped, and it is dropped value first (the caller's ADR 4313).
///
/// Made by [`Device::in_section`](crate::Device::in_section) or
/// [`Presenter::in_section`](crate::Presenter::in_section). It reads and writes as the value it
/// wraps, and it never gives the value up: a value moved out would be released wherever its new
/// owner let it go, which is the hole this type closes.
pub struct InSection<T> {
    /// Declared first, so that it is released first: this order is the type's whole purpose,
    /// and the only place in a host's tree where a field's position decides when device memory is
    /// freed.
    value: T,
    /// The device's lifetime section, shared with the device and every other [`InSection`]
    /// of it; the section ends when the last share is released.
    section: Arc<Open>,
}

impl<T> InSection<T> {
    pub(crate) fn new(value: T, section: Arc<Open>) -> Self {
        Self { value, section }
    }

    /// Another value kept inside the same device's lifetime section, for a holder that has this
    /// one and not the device — a window's thread that has a renderer's texture and must keep a
    /// channel of them.
    pub fn in_section<U>(&self, value: U) -> InSection<U> {
        InSection::new(value, Arc::clone(&self.section))
    }

    /// `work` on the value, inside a [`DeviceWork::Frame`] section of the device it shares.
    ///
    /// For a caller that records, submits and waits on the device through its own handles
    /// ([`Device::wgpu`](crate::Device::wgpu)) rather than through this crate's calls, each of
    /// which opens its own section: without one, that work is inside the device's lifetime
    /// section and no other, so a hook that times holds or serialises frames is told nothing of
    /// it (the caller's ADR 2664, ADR 8560).
    pub fn framed<'value, R>(&'value self, work: impl FnOnce(&'value T) -> R) -> R {
        let _frame = Open::begin(DeviceWork::Frame, self.section.section.device_type);
        work(&self.value)
    }

    /// [`Self::framed`], for work that changes the value.
    pub fn framed_mut<'value, R>(&'value mut self, work: impl FnOnce(&'value mut T) -> R) -> R {
        let _frame = Open::begin(DeviceWork::Frame, self.section.section.device_type);
        work(&mut self.value)
    }
}

impl<T> std::ops::Deref for InSection<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> std::ops::DerefMut for InSection<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for InSection<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("InSection").field(&self.value).finish()
    }
}
