//! Image placements' bindings, kept between frames.
//!
//! An image placement is one quad with a uniform buffer and a bind group of its own
//! (`super::rare`). A frame drawn again — a repaint, an overlay moved over a still page —
//! places the same images in the same places, and making those two objects again was most of
//! what such a frame created on a page of many images (ADRs 8802, 10254).
//!
//! # Why a kept binding is never a stale one
//!
//! **The key is everything the binding was made from**, so a placement that differs in any of
//! it finds nothing here:
//!
//! - the texture's view, compared as the object it is and held by the key, so that no later
//!   view can be mistaken for it: a released image, another reduction and a texture of another
//!   size or format are each another view;
//! - the uniform's bytes, which carry the placement, the clip, the alpha, the filter and the
//!   attachment's size and origin. A kept buffer is never written again.
//!
//! The binding's other inputs are the device's for its life — the sampler and the one-texel
//! dummy — because only a placement under no soft mask and no residue clip is kept: a mask's
//! texture and the frame's scratch are made per frame, and keeping a binding of one would keep
//! the texture. A texture's *texels* may change under a kept binding (`ensure_paint_textures`
//! fills an image where frames sample it), and a binding reads the texture as it is when the
//! draw runs. The cache is a field of the [`Device`](super::Device), so a device made after a
//! loss starts with none.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use super::rare::IMAGE_PARAMS_BYTES;

/// How many placements' bindings a device keeps.
///
/// A bound and not a tuning: a page may place one image a hundred thousand times, and what is
/// kept between frames is charged to nobody's budget. 256 uniforms of 160 bytes are 40 KiB
/// before the driver's rounding. A page past it keeps 256 and makes the rest each frame.
pub(super) const KEPT_PLACEMENTS: usize = 256;

/// What an image placement's binding was made from.
#[derive(Debug, PartialEq, Eq, Hash)]
struct Placement {
    view: wgpu::TextureView,
    params: [u8; IMAGE_PARAMS_BYTES],
}

/// A kept binding and the last frame that drew with it.
#[derive(Debug)]
struct Kept {
    bind: wgpu::BindGroup,
    frame: u64,
}

#[derive(Debug, Default)]
struct Store {
    kept: HashMap<Placement, Kept>,
    /// The frame being drawn, counted by [`KeptImageBinds::begin_frame`].
    frame: u64,
    /// The last frame that dropped what it had not drawn, so that a page past the bound walks
    /// the store once a frame and not once a placement.
    swept: u64,
}

/// The bindings of the image placements this device drew lately.
///
/// Behind a lock because a frame is recorded through a shared borrow of the device. One thread
/// records a frame, so nothing waits for it.
#[derive(Debug, Default)]
pub(super) struct KeptImageBinds(Mutex<Store>);

impl KeptImageBinds {
    /// Counts a frame. A placement drawn since the last call is in use and is not dropped.
    pub(super) fn begin_frame(&mut self) {
        let store = self.0.get_mut().unwrap_or_else(PoisonError::into_inner);
        store.frame = store.frame.saturating_add(1);
    }

    /// The binding made of `view` and `params`, or `make`'s, kept where there is room for it.
    pub(super) fn get_or_make(
        &self,
        view: &wgpu::TextureView,
        params: [u8; IMAGE_PARAMS_BYTES],
        make: impl FnOnce() -> wgpu::BindGroup,
    ) -> wgpu::BindGroup {
        // Every write below leaves the store whole, so a panic elsewhere under the lock left
        // nothing half done.
        let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let store = &mut *guard;
        let placement = Placement {
            view: view.clone(),
            params,
        };
        let frame = store.frame;
        if let Some(kept) = store.kept.get_mut(&placement) {
            kept.frame = frame;
            return kept.bind.clone();
        }
        let bind = make();
        if store.kept.len() >= KEPT_PLACEMENTS && store.swept != frame {
            store.swept = frame;
            store.kept.retain(|_, kept| kept.frame == frame);
        }
        if store.kept.len() < KEPT_PLACEMENTS {
            let kept = Kept {
                bind: bind.clone(),
                frame,
            };
            store.kept.insert(placement, kept);
        }
        bind
    }

    /// Drops every binding of `view`, whose texture its image is being released with: a kept
    /// binding holds the texture's memory, and nothing will ask for this one again.
    pub(super) fn forget(&mut self, view: &wgpu::TextureView) {
        let store = self.0.get_mut().unwrap_or_else(PoisonError::into_inner);
        store.kept.retain(|placement, _| placement.view != *view);
    }
}
