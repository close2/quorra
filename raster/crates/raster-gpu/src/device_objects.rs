//! How many device objects a frame creates, and what the host spends creating them.
//!
//! A frame makes uniform buffers and bind groups per pass, per composite, per soft mask, per image
//! and per shading op, and a cache for any of them is argued from their share of the frame, not
//! from the number of sites (ADR 8802). Every `create_buffer`, `create_bind_group` and
//! `create_texture` this crate makes goes through `buffer`, `bind_group` or `texture`, so a
//! count read before a frame and after it is what the frame made, and the time is what the host
//! spent inside the driver's create calls.
//!
//! # Why the count is the calling thread's
//!
//! A frame is built on the thread that asked for it, and tests run on threads of one process, so
//! a process-wide count would take another test's frames for this one's (ADR 7885). A frame whose
//! encode is divided across threads (`threads`) reports only what the calling thread created; the
//! device objects of a frame are made at submission, which is the calling thread's.
//!
//! # What it costs
//!
//! One `Cell` bump and two `Instant::now()` reads, about 40 ns, against a create call of
//! microseconds; the census test prints both so the figure is the run's, not this comment's.

use std::cell::Cell;
use std::time::{Duration, Instant};

/// What this thread has created so far. Read it before and after a frame and take
/// [`Census::since`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Census {
    /// Buffers created: uniforms, storage, staging, readback and timestamp buffers alike.
    pub buffers: u64,
    /// Bind groups created.
    pub bind_groups: u64,
    /// Textures created, layer pool and scratch coverage textures included.
    pub textures: u64,
    /// Host time spent inside the three create calls, in nanoseconds.
    pub host_nanos: u64,
}

impl Census {
    /// What was created between `earlier` and `self`, each count saturating at zero.
    #[must_use]
    pub fn since(&self, earlier: &Self) -> Self {
        Self {
            buffers: self.buffers.saturating_sub(earlier.buffers),
            bind_groups: self.bind_groups.saturating_sub(earlier.bind_groups),
            textures: self.textures.saturating_sub(earlier.textures),
            host_nanos: self.host_nanos.saturating_sub(earlier.host_nanos),
        }
    }

    /// The host time spent creating, as a [`Duration`].
    #[must_use]
    pub fn host_time(&self) -> Duration {
        Duration::from_nanos(self.host_nanos)
    }
}

thread_local! {
    static CENSUS: Cell<Census> = const { Cell::new(Census { buffers: 0, bind_groups: 0, textures: 0, host_nanos: 0 }) };
}

/// Everything the calling thread has created since it started.
#[must_use]
pub fn read() -> Census {
    CENSUS.with(Cell::get)
}

/// Run `create`, and add one to the count `bump` names and its duration to the host time.
fn counted<T>(create: impl FnOnce() -> T, bump: impl FnOnce(&mut Census)) -> T {
    let started = Instant::now();
    let made = create();
    let spent = u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
    CENSUS.with(|cell| {
        let mut census = cell.get();
        bump(&mut census);
        census.host_nanos = census.host_nanos.saturating_add(spent);
        cell.set(census);
    });
    made
}

/// `device.create_buffer`, counted.
pub(crate) fn buffer(
    device: &wgpu::Device,
    descriptor: &wgpu::BufferDescriptor<'_>,
) -> wgpu::Buffer {
    counted(
        || device.create_buffer(descriptor),
        |census| census.buffers = census.buffers.saturating_add(1),
    )
}

/// `device.create_bind_group`, counted.
pub(crate) fn bind_group(
    device: &wgpu::Device,
    descriptor: &wgpu::BindGroupDescriptor<'_>,
) -> wgpu::BindGroup {
    counted(
        || device.create_bind_group(descriptor),
        |census| census.bind_groups = census.bind_groups.saturating_add(1),
    )
}

/// `device.create_texture`, counted.
pub(crate) fn texture(
    device: &wgpu::Device,
    descriptor: &wgpu::TextureDescriptor<'_>,
) -> wgpu::Texture {
    counted(
        || device.create_texture(descriptor),
        |census| census.textures = census.textures.saturating_add(1),
    )
}
