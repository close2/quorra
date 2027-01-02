//! The surface's lifecycle: format negotiation at construction, configuration and
//! acquisition per frame — and **who holds it**, which since ADR 0056 is a question
//! with three answers rather than two.
//!
//! Tier 2 of brief section 2.4 — the target kind that pays no readback at all, which section 6.1
//! measured as the largest single item in an offscreen frame. Everything here serves one rule:
//! a surface problem is a typed refusal ([`RenderError::SurfaceUnavailable`]) the
//! caller can retry on, never a quietly skipped frame.

use crate::error::{DeviceError, RenderError, SurfaceProblem};

/// Where the surface is: never existed, held by the device, or out with a
/// [`Presenter`](crate::present::Presenter).
///
/// One field rather than an `Option` beside a flag, because the third case is a state
/// and not a modifier: `Target::Surface` is refused in two of the three and **in
/// different words**, which is principle 6 applied to a distinction a host can act on.
/// A host that detached its presenter and forgot is not a host that built a headless
/// device, and telling it the wrong one costs it the diagnosis.
pub(crate) enum SurfaceSlot {
    /// [`Device::headless`](crate::device::Device::headless): no surface, and there
    /// never was one.
    Headless,
    /// The device holds it, which is what lets
    /// [`Target::Surface`](crate::target::Target::Surface) draw.
    Held(SurfaceState),
    /// A [`Presenter`](crate::present::Presenter) holds it, on whatever thread the host
    /// has put it on.
    Detached,
}

impl std::fmt::Debug for SurfaceSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Headless => f.write_str("Headless"),
            Self::Held(state) => f.debug_tuple("Held").field(state).finish(),
            Self::Detached => f.write_str("Detached"),
        }
    }
}

impl SurfaceSlot {
    /// The surface a frame is about to draw into, or the refusal naming why there is
    /// none: [`RenderError::NoSurface`] for a headless device,
    /// [`RenderError::PresenterDetached`] for one whose presenter is out.
    pub(crate) fn held_mut(&mut self) -> Result<&mut SurfaceState, RenderError> {
        match self {
            Self::Held(state) => Ok(state),
            Self::Headless => Err(RenderError::NoSurface),
            Self::Detached => Err(RenderError::PresenterDetached),
        }
    }

    /// The format the warm-up thread compiles the presenting lanes for (ADR 0043), or
    /// `None` when there is no surface to learn one from. Asked at construction, where
    /// the slot cannot yet be [`SurfaceSlot::Detached`].
    pub(crate) fn format(&self) -> Option<wgpu::TextureFormat> {
        match self {
            Self::Held(state) => Some(state.format()),
            Self::Headless | Self::Detached => None,
        }
    }

    /// Take the surface out, leaving [`SurfaceSlot::Detached`] behind. `None` for a
    /// headless device and `None` on the second call — in both there is nothing to
    /// hand over, and neither is changed by being asked.
    pub(crate) fn detach(&mut self) -> Option<SurfaceState> {
        match std::mem::replace(self, Self::Detached) {
            Self::Held(state) => Some(state),
            other => {
                *self = other;
                None
            }
        }
    }

    /// Whether this slot is waiting for a surface to come back — the question
    /// [`Device::attach_presenter`](crate::device::Device::attach_presenter) asks before
    /// it consumes the presenter, so that a refusal can hand it back intact.
    pub(crate) fn is_detached(&self) -> bool {
        matches!(self, Self::Detached)
    }

    /// Put a surface back. Only ever called after [`SurfaceSlot::is_detached`] said yes;
    /// the assertion states that rather than leaving it to be inferred.
    pub(crate) fn attach(&mut self, state: SurfaceState) {
        debug_assert!(
            self.is_detached(),
            "a surface may only be attached to a device that handed one out"
        );
        *self = Self::Held(state);
    }
}

/// The two formats of a window's picture: the one the screen takes it in, and the one it is
/// drawn through.
///
/// They differ on a screen that takes sRGB formats alone. What a frame holds is already what
/// the screen is to show, and a store through such a format would encode it a second time:
/// every tone between black and white comes out too light. A view in the format without the
/// encoding stores the same bytes as they are, which are the bytes the screen expects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Formats {
    /// What the swapchain is configured in.
    swapchain: wgpu::TextureFormat,
    /// What a frame is drawn through, and what its pipelines are compiled for.
    drawn: wgpu::TextureFormat,
}

impl Formats {
    /// The formats for a screen that offers `offered`, or `None` where no offer takes a frame's
    /// bytes as they are.
    ///
    /// `with_views` is whether the adapter draws to a window's picture through another format
    /// than its own ([`wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS`]).
    fn choose(offered: &[wgpu::TextureFormat], with_views: bool) -> Option<Self> {
        use wgpu::TextureFormat::{
            Bgra8Unorm, Bgra8UnormSrgb, Rgb10a2Unorm, Rgba8Unorm, Rgba8UnormSrgb,
        };
        let as_it_is = [Bgra8Unorm, Rgba8Unorm, Rgb10a2Unorm]
            .into_iter()
            .map(|format| (format, format));
        let through_a_view = [(Bgra8UnormSrgb, Bgra8Unorm), (Rgba8UnormSrgb, Rgba8Unorm)];
        as_it_is
            .chain(through_a_view.into_iter().filter(|_| with_views))
            .find(|(swapchain, _)| offered.contains(swapchain))
            .map(|(swapchain, drawn)| Self { swapchain, drawn })
    }

    /// What the swapchain has to be told beside its own format.
    fn views(self) -> Vec<wgpu::TextureFormat> {
        if self.drawn == self.swapchain {
            Vec::new()
        } else {
            vec![self.drawn]
        }
    }
}

/// The view a frame is drawn to its `target` through, in the format it is `drawn` in.
pub(crate) fn view_to_draw(
    target: &wgpu::Texture,
    drawn: wgpu::TextureFormat,
) -> wgpu::TextureView {
    target.create_view(&wgpu::TextureViewDescriptor {
        format: Some(drawn),
        ..wgpu::TextureViewDescriptor::default()
    })
}

/// The surface and the choices made for it at construction.
pub(crate) struct SurfaceState {
    surface: wgpu::Surface<'static>,
    formats: Formats,
    present_mode: wgpu::PresentMode,
    alpha_mode: wgpu::CompositeAlphaMode,
    /// The size the surface is currently configured for, if any.
    configured: Option<(u32, u32)>,
    /// Set when the surface reported itself suboptimal, outdated or timed out, or
    /// when [`SurfaceState::invalidate`] was called; forces a reconfigure — a fresh
    /// swapchain — on the next frame.
    needs_reconfigure: bool,
    /// Whether the last [`SurfaceState::acquire`] configured before it acquired. A fact
    /// about the call that just happened, kept because a swapchain replaced under a
    /// presenter is the one thing that makes one present cost unlike its neighbours,
    /// and [`PresentCost`](crate::present::PresentCost) reports it as the exact thing it
    /// is rather than as a duration it would be inferred from.
    reconfigured: bool,
}

impl std::fmt::Debug for SurfaceState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SurfaceState")
            .field("formats", &self.formats)
            .field("configured", &self.configured)
            .finish_non_exhaustive()
    }
}

impl SurfaceState {
    /// Negotiate the surface's format and modes against the chosen adapter.
    ///
    /// # Errors
    ///
    /// [`DeviceError::SurfaceUnsupported`] when the adapter offers no format for this
    /// surface that a frame's bytes can be stored in as they are.
    pub(crate) fn new(
        surface: wgpu::Surface<'static>,
        adapter: &wgpu::Adapter,
        adapter_name: &str,
    ) -> Result<Self, DeviceError> {
        let caps = surface.get_capabilities(adapter);
        let with_views = adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS);
        let Some(formats) = Formats::choose(&caps.formats, with_views) else {
            return Err(DeviceError::SurfaceUnsupported {
                adapter: adapter_name.to_owned(),
                offered: caps.formats,
            });
        };
        // Fifo is the one mode WebGPU guarantees; the alpha mode preference order is
        // the capability list's own.
        let alpha_mode = caps
            .alpha_modes
            .first()
            .copied()
            .unwrap_or(wgpu::CompositeAlphaMode::Auto);
        Ok(Self {
            surface,
            formats,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode,
            configured: None,
            needs_reconfigure: false,
            reconfigured: false,
        })
    }

    /// The size this surface is configured for, if it has been configured at all.
    ///
    /// What a detached [`Presenter`](crate::present::Presenter) starts out believing the
    /// window is: `None` on a device that has not presented a frame yet, and then the
    /// presenter has nothing to present at until the host says
    /// ([`Presenter::resize`](crate::present::Presenter::resize)). Guessing a size here
    /// would configure a swapchain for a window nobody described.
    pub(crate) fn configured_size(&self) -> Option<(u32, u32)> {
        self.configured
    }

    /// Whether the last [`SurfaceState::acquire`] replaced the swapchain first.
    pub(crate) fn reconfigured(&self) -> bool {
        self.reconfigured
    }

    /// The format every frame presented here is drawn through ([`view_to_draw`]), and therefore what the warm-up thread compiles the presenting
    /// lanes for (ADR 0043).
    pub(crate) fn format(&self) -> wgpu::TextureFormat {
        self.formats.drawn
    }

    /// Force a reconfigure before the next acquire, replacing the swapchain.
    ///
    /// Called when the presentation stack may hold state a retry cannot clear: a
    /// frame that failed after its texture was acquired (the drop leaves an acquire
    /// semaphore no submission will wait on), or a host asking through
    /// [`Device::invalidate_surface`](crate::device::Device::invalidate_surface).
    pub(crate) fn invalidate(&mut self) {
        self.needs_reconfigure = true;
    }

    /// Configure (when the size changed or the surface asked for it) and acquire the
    /// next texture.
    pub(crate) fn acquire(
        &mut self,
        gpu: &wgpu::Device,
        width: u32,
        height: u32,
    ) -> Result<wgpu::SurfaceTexture, RenderError> {
        self.reconfigured = self.configured != Some((width, height)) || self.needs_reconfigure;
        if self.reconfigured {
            self.surface.configure(
                gpu,
                &wgpu::SurfaceConfiguration {
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    format: self.formats.swapchain,
                    width,
                    height,
                    present_mode: self.present_mode,
                    desired_maximum_frame_latency: 2,
                    alpha_mode: self.alpha_mode,
                    view_formats: self.formats.views(),
                    color_space: wgpu::SurfaceColorSpace::Auto,
                },
            );
            self.configured = Some((width, height));
            self.needs_reconfigure = false;
        }
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => Ok(texture),
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                // Still a correct frame; reconfigure next time for the better one.
                self.needs_reconfigure = true;
                Ok(texture)
            }
            wgpu::CurrentSurfaceTexture::Timeout => {
                // A timeout can mean a swapchain whose images are all stuck behind
                // acquire semaphores nothing will ever signal — a state a retry
                // alone never leaves (the viewer observed exactly this: every
                // subsequent acquire timing out, permanently). Reconfiguring
                // replaces the swapchain, which is the one recovery wgpu offers.
                self.needs_reconfigure = true;
                Err(RenderError::SurfaceUnavailable {
                    reason: SurfaceProblem::Timeout,
                })
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.needs_reconfigure = true;
                Err(RenderError::SurfaceUnavailable {
                    reason: SurfaceProblem::Outdated,
                })
            }
            wgpu::CurrentSurfaceTexture::Occluded => Err(RenderError::SurfaceUnavailable {
                reason: SurfaceProblem::Occluded,
            }),
            wgpu::CurrentSurfaceTexture::Lost => Err(RenderError::SurfaceUnavailable {
                reason: SurfaceProblem::Lost,
            }),
            wgpu::CurrentSurfaceTexture::Validation => Err(RenderError::SurfaceUnavailable {
                reason: SurfaceProblem::Validation,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use wgpu::TextureFormat::{
        Bgra8Unorm, Bgra8UnormSrgb, Rgb10a2Unorm, Rgba8Unorm, Rgba8UnormSrgb, Rgba16Float,
    };

    use super::{Formats, view_to_draw};
    use crate::device::Device;
    use crate::startup::Options;

    #[test]
    fn a_format_that_stores_what_is_drawn_is_taken_before_one_that_encodes_it() {
        for offered in [
            vec![Bgra8UnormSrgb, Bgra8Unorm],
            vec![Bgra8UnormSrgb, Rgba8Unorm],
            vec![Rgba16Float, Rgba8UnormSrgb, Rgb10a2Unorm],
        ] {
            let chosen = Formats::choose(&offered, true).expect("one of them stores bytes");
            assert!(!chosen.swapchain.is_srgb(), "{offered:?}: {chosen:?}");
            assert_eq!(chosen.drawn, chosen.swapchain);
            assert_eq!(chosen.views(), []);
        }
    }

    #[test]
    fn a_screen_of_srgb_formats_alone_is_drawn_through_a_view_that_does_not_encode() {
        for (offered, drawn) in [(Bgra8UnormSrgb, Bgra8Unorm), (Rgba8UnormSrgb, Rgba8Unorm)] {
            let chosen = Formats::choose(&[offered], true).expect("a view stores bytes");
            assert_eq!(chosen.swapchain, offered);
            assert_eq!(chosen.drawn, drawn);
            assert_eq!(chosen.views(), [drawn]);
        }
    }

    /// Nothing wrong is shown: the window is refused, and its host draws on the processor.
    #[test]
    fn a_screen_no_frame_s_bytes_can_go_to_is_refused() {
        assert_eq!(Formats::choose(&[Bgra8UnormSrgb], false), None);
        assert_eq!(Formats::choose(&[Rgba16Float], true), None);
        assert_eq!(Formats::choose(&[], true), None);
    }

    /// A picture in an encoding format stands in for the window's: a grey of 128 drawn to it
    /// is the byte 128, where a view in the format's own encoding leaves 188.
    #[test]
    fn what_is_drawn_through_the_view_reaches_the_screen_s_bytes_as_it_is() {
        let device = Device::headless(&Options {
            adapter: Some("llvmpipe".into()),
            ..Options::default()
        })
        .expect("llvmpipe is present wherever this suite runs");
        let (gpu, queue) = device.wgpu();
        let size = wgpu::Extent3d {
            width: 64,
            height: 1,
            depth_or_array_layers: 1,
        };
        let formats = Formats::choose(&[Rgba8UnormSrgb], true).expect("a view stores bytes");
        let screen = gpu.create_texture(&wgpu::TextureDescriptor {
            label: Some("a screen's picture"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: formats.swapchain,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &formats.views(),
        });
        let read = gpu.create_buffer(&wgpu::BufferDescriptor {
            label: Some("its bytes"),
            size: 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let first_byte = |drawn| {
            let mut encoder =
                gpu.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            let view = view_to_draw(&screen, drawn);
            let grey = 128.0 / 255.0;
            drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: grey,
                            g: grey,
                            b: grey,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..wgpu::RenderPassDescriptor::default()
            }));
            encoder.copy_texture_to_buffer(
                screen.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &read,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(256),
                        rows_per_image: None,
                    },
                },
                size,
            );
            queue.submit([encoder.finish()]);
            read.slice(..).map_async(wgpu::MapMode::Read, |mapped| {
                mapped.expect("the buffer can be read");
            });
            gpu.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(crate::device::DEVICE_WAIT),
            })
            .expect("the device answers");
            let byte = read.slice(..).get_mapped_range().expect("it is mapped")[0];
            read.unmap();
            byte
        };
        assert_eq!(first_byte(formats.drawn), 128);
        assert_eq!(first_byte(formats.swapchain), 188);
    }
}
