//! What one present records: a bind group per layer, the layer's own rectangle drawn
//! for each, one submission — and the uniform bytes `present.wgsl` reads.
//!
//! Split from [`Presenter`](super::Presenter) along the seam that matters here: this
//! module is what a present *does to the device*, and its parent is who may ask. The
//! order the two halves run in is the parent's, and it is load-bearing — **everything
//! fallible happens before the swapchain texture is acquired**, because a texture
//! acquired and then dropped unpresented leaves an acquire semaphore no submission will
//! ever wait on, and enough of those time out every later acquire, permanently. So
//! [`bind_layers`] (which can refuse) takes no target, and [`record`] (which cannot)
//! takes one.

use raster_scene::ImageFilter;

use super::layer::Placed;
use super::{Layer, Texels};
use crate::error::{LayerProblem, RenderError};
use crate::pipeline::captured;

/// The 64 bytes `present.wgsl`'s `Params` reads, in its order: the placement's inverse
/// in §8.3.3's `[a b c d e f]` order across two `vec4f`s, the filter, whether the layer
/// is a part of its texture, the rectangle the vertex stage draws, and the texels the
/// layer shows.
///
/// The `vec4f` split is the shader's arithmetic written down: `inv0` is the linear part
/// a fragment's centre is multiplied by, `inv1.xy` the translation added to it. The
/// third lane of `inv1` is the filter as a float because a `u32` there would make the
/// struct's uniform layout depend on a mixed-type rule for nothing gained.
///
/// **`bounds` is converted to clip space here**, and this is the only place in the
/// present path that knows how big the target is: the layer's own arithmetic is in
/// device pixels, where a bound can be reasoned about and asserted on, and the two
/// divisions that turn it into what a vertex stage wants live beside the write that
/// needs them (ADR 0058).
fn params_bytes(
    placed: Placed,
    filter: ImageFilter,
    shown: Texels,
    a_part: bool,
    target: (u32, u32),
) -> [u8; 64] {
    let filter = match filter {
        // A presented layer has no document placement for `Auto` to resolve against —
        // the variant belongs to the *scene's* image command (ADR 0089) — so a host
        // that passes it here gets the tap a smoothed layer gets.
        ImageFilter::Linear | ImageFilter::Auto { .. } => 1.0,
        ImageFilter::Nearest => 0.0,
    };
    let inverse = placed.inverse;
    let [left, top, right, bottom] = placed.bounds;
    // Device pixels to clip space: x doubles across the target and y is inverted,
    // because clip space puts +1 at the top where a device row 0 is. Neither divisor
    // can be zero — a present at a target with no pixels is refused by name before any
    // layer is looked at (`RenderError::ZeroSizeTarget`).
    #[expect(clippy::cast_precision_loss)] // a target's extent is exact in f32
    let (width, height) = (target.0 as f32, target.1 as f32);
    let clip_x = |x: f32| 2.0 * x / width - 1.0;
    let clip_y = |y: f32| 1.0 - 2.0 * y / height;
    #[expect(clippy::cast_precision_loss)] // a texture's extent is exact in f32
    let texel = |at: u32| at as f32;
    let values = [
        inverse.a,
        inverse.b,
        inverse.c,
        inverse.d, // inv0
        inverse.e,
        inverse.f,
        filter,
        if a_part { 1.0 } else { 0.0 }, // inv1
        clip_x(left),
        clip_y(top),
        clip_x(right),
        clip_y(bottom), // bounds
        texel(shown.left),
        texel(shown.top),
        texel(shown.right),
        texel(shown.bottom), // source
    ];
    let mut bytes = [0_u8; 64];
    for (slot, value) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(values) {
        slot.copy_from_slice(&value.to_le_bytes());
    }
    bytes
}

/// One layer's bind group: its uniform, its texture and the filtering sampler.
///
/// This is where a texture's **provenance** is checked, and it is checked by `wgpu`
/// rather than by us: `wgpu::Texture` (version 30) exposes size, format, usage and
/// shape and not the device that made it, so a texture from another device can only be
/// found by offering it to this one. The offer happens inside a validation error scope,
/// so what would otherwise be an uncaptured error — a panic, on whatever thread the
/// host put this presenter on — becomes [`LayerProblem::Unbindable`] instead (ADR 0042's
/// rule, applied to the one creation a presenter makes).
fn bind_layer(
    gpu: &wgpu::Device,
    queue: &wgpu::Queue,
    sampler: &wgpu::Sampler,
    layout: &wgpu::BindGroupLayout,
    layer: &Layer<'_>,
    placed: Placed,
    target: (u32, u32),
) -> Result<wgpu::BindGroup, LayerProblem> {
    let bytes = params_bytes(
        placed,
        layer.filter,
        layer.part(),
        layer.within.is_some(),
        target,
    );
    let uniform = crate::device_objects::buffer(
        gpu,
        &wgpu::BufferDescriptor {
            label: Some("raster present placement"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        },
    );
    queue.write_buffer(&uniform, 0, &bytes);
    let (bind, detail) = captured(gpu, || {
        // Mip 0 explicitly: a layer with more than one level is legitimate and the
        // presenter puts its full-size level on the window, rather than letting a
        // default view's level count decide what `textureLoad(…, 0)` even means.
        let view = layer.texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("raster present layer"),
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_mip_level: 0,
            mip_level_count: Some(1),
            base_array_layer: 0,
            array_layer_count: Some(1),
            ..Default::default()
        });
        crate::device_objects::bind_group(
            gpu,
            &wgpu::BindGroupDescriptor {
                label: Some("raster present"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                ],
            },
        )
    });
    match detail {
        Some(detail) => Err(LayerProblem::Unbindable { detail }),
        // The uniform buffer is not returned and is not dropped either: the bind group
        // holds it, which is what keeps it alive across the submission.
        None => Ok(bind),
    }
}

/// Every layer's bind group, in the order they will be drawn, or the first refusal.
///
/// Takes the target's **size** and not the target: a rectangle in clip space is a
/// fraction of the window and cannot be computed without one, and a number is not a
/// swapchain texture — nothing here has acquired anything, so a refusal still costs the
/// swapchain nothing.
///
/// # Errors
///
/// [`RenderError::LayerRefused`] naming the layer's index and what did not hold.
pub(super) fn bind_layers(
    gpu: &wgpu::Device,
    queue: &wgpu::Queue,
    sampler: &wgpu::Sampler,
    layout: &wgpu::BindGroupLayout,
    layers: &[Layer<'_>],
    target: (u32, u32),
) -> Result<Vec<wgpu::BindGroup>, RenderError> {
    let mut binds = Vec::with_capacity(layers.len());
    for (index, layer) in layers.iter().enumerate() {
        let placed = layer.check(index, target)?;
        let bind = bind_layer(gpu, queue, sampler, layout, layer, placed, target)
            .map_err(|reason| RenderError::LayerRefused { index, reason })?;
        binds.push(bind);
    }
    Ok(binds)
}

/// Clear the window and draw every layer over it, in order, and submit.
///
/// Infallible by construction, which is what makes it safe to run after the acquire:
/// the pipeline is already built, every bind group is already made and validated, and
/// what is left is recording and one submission.
///
/// The clear is not an optimisation to skip when a layer covers the window: a page is
/// rendered onto transparency (brief section 3), the layers are put over that, and a window whose
/// previous contents survived where nothing was drawn would be showing a frame that is
/// partly two frames old. A present of no layers at all is a legitimate present — it
/// clears the window, which is what a host with nothing to show asked for.
pub(super) fn record(
    gpu: &wgpu::Device,
    queue: &wgpu::Queue,
    pipeline: &wgpu::RenderPipeline,
    target: &wgpu::TextureView,
    binds: &[wgpu::BindGroup],
) {
    let mut recorder = gpu.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("raster present"),
    });
    {
        let mut pass = recorder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("raster present"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        for bind in binds {
            pass.set_bind_group(0, bind, &[]);
            // Four vertices, one strip: the layer's own rectangle, whose corners this
            // layer's uniform carries (ADR 0058). A layer that reaches no pixel of the
            // target draws an empty rectangle and no fragment, which is the same
            // nothing the fragment stage's bounds test used to produce a window at a
            // time.
            pass.draw(0..4, 0..1);
        }
    }
    queue.submit(std::iter::once(recorder.finish()));
}

#[cfg(test)]
// Test-file policy: a fixture that cannot run must fail loudly. And the clip coordinates
// below are asserted against the same two operations that produced them — a doubling and
// a division by a power of two, both exact — so equality is the assertion and a tolerance
// would weaken it.
mod tests {
    use raster_scene::{Affine, ImageFilter};

    use super::{Layer, Placed, Texels, bind_layers, params_bytes};
    use crate::device::Device;
    use crate::error::{LayerProblem, RenderError};
    use crate::pipeline::WARM_FORMAT;
    use crate::shaders;
    use crate::shaders::layout::{Lane, check};
    use crate::startup::Options;

    /// Two devices of **one** instance, on the software adapter.
    ///
    /// One instance because that is the arrangement in which "another device" is a
    /// question `wgpu` can answer: resource identifiers are per-instance, so a texture
    /// from a *second instance* is not a foreign resource to wgpu-core but a
    /// non-existent one, and looking it up panics inside `wgpu` before any error scope
    /// is consulted. That is a property of `wgpu` 30 rather than of this crate — the
    /// same panic is what `Target::Texture` has always had for the same input — and it
    /// is why the hoisted-instance constructors (`Device::headless_with_instance`,
    /// `Device::for_surface_with_instance`) are the ones a host with two devices wants.
    fn two_devices() -> (Device, Device) {
        let instance = crate::startup::create_instance();
        let options = Options {
            adapter: Some("llvmpipe".into()),
            ..Options::default()
        };
        let first = Device::headless_with_instance(&instance, &options)
            .expect("llvmpipe is present wherever this suite runs");
        let second = Device::headless_with_instance(&instance, &options)
            .expect("a second device on the same instance");
        (first, second)
    }

    /// A texture satisfying the whole layer contract, on `device`.
    fn layer_texture(device: &Device) -> wgpu::Texture {
        let (gpu, _) = device.wgpu();
        crate::device_objects::texture(
            gpu,
            &wgpu::TextureDescriptor {
                label: Some("a layer"),
                size: wgpu::Extent3d {
                    width: 32,
                    height: 16,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: WARM_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
        )
    }

    /// Bind `texture` as a layer of `device`, and say what happened.
    fn bind_on(device: &Device, texture: &wgpu::Texture) -> Result<(), RenderError> {
        let (gpu, queue) = device.wgpu();
        let sampler = gpu.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("a filtering sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let layout = device.pipelines().present_layout();
        bind_layers(
            gpu,
            queue,
            &sampler,
            &layout,
            &[Layer {
                texture,
                placement: Affine::IDENTITY,
                filter: ImageFilter::Linear,
                within: None,
            }],
            (64, 64),
        )
        .map(drop)
    }

    /// **A layer from another device is refused by name, not by a panic.**
    ///
    /// `wgpu::Texture` does not say which device made it (version 30 offers its size,
    /// format, usage and shape and nothing else), so the question is put to `wgpu`
    /// itself — inside a validation error scope, because the default handler for an
    /// uncaptured error is a panic on whatever thread the host put the presenter on.
    /// This is the one refusal in the layer contract that cannot be checked from
    /// outside, and it is the one the caller's arrangement makes reachable: two devices
    /// exist in that process, and a texture is a handle that says nothing about which.
    #[test]
    fn a_layer_from_another_device_is_a_named_refusal() {
        let (mine, other) = two_devices();
        let stranger = layer_texture(&other);
        match bind_on(&mine, &stranger) {
            Err(RenderError::LayerRefused {
                index,
                reason: LayerProblem::Unbindable { detail },
            }) => {
                assert_eq!(index, 0);
                assert!(!detail.is_empty(), "the refusal carries what wgpu said");
            }
            other => panic!("expected a named layer refusal, got {other:?}"),
        }
    }

    /// The accepting direction, without which the assertion above could pass by
    /// refusing every texture (ADR 0052).
    #[test]
    fn a_layer_from_this_device_binds() {
        let (mine, _) = two_devices();
        let texture = layer_texture(&mine);
        bind_on(&mine, &texture).expect("a texture this device made is bindable");
    }

    /// The host's bytes are `struct Params` of `present.wgsl`, field for field, at the
    /// offsets WGSL section 14.4.4 and section 14.4.6 put them at — the gate every uniform writer in
    /// this crate carries, because `wgpu` checks a uniform's size and never its layout.
    ///
    /// Each field gets a distinct value so that two of one width exchanged fails.
    #[test]
    fn the_present_params_are_written_where_the_shader_reads_them() {
        let inverse = Affine {
            a: 1.5,
            b: 2.5,
            c: 3.5,
            d: 4.5,
            e: 5.5,
            f: 6.5,
        };
        // A target of 2×2 pixels makes each clip coordinate a distinct small number:
        // device x 0 → −1, 1 → 0, and device y 0 → 1, 2 → −1.
        let placed = Placed {
            inverse,
            bounds: [0.0, 0.0, 1.0, 2.0],
        };
        let shown = Texels {
            left: 7,
            top: 9,
            right: 640,
            bottom: 480,
        };
        let bytes = params_bytes(placed, ImageFilter::Linear, shown, true, (2, 2));
        check(
            shaders::PRESENT,
            "Params",
            &bytes,
            &[
                ("inv0", Lane::Vec4([1.5, 2.5, 3.5, 4.5])),
                ("inv1", Lane::Vec4([5.5, 6.5, 1.0, 1.0])),
                ("bounds", Lane::Vec4([-1.0, 1.0, 0.0, -1.0])),
                ("source", Lane::Vec4([7.0, 9.0, 640.0, 480.0])),
            ],
        );
    }

    /// The filter is a number the shader compares against 0.5, so which number each
    /// variant is is part of the contract rather than an encoding detail.
    #[test]
    fn nearest_is_zero_and_linear_is_one() {
        let placed = Placed {
            inverse: Affine::IDENTITY,
            bounds: [0.0, 0.0, 1.0, 1.0],
        };
        let one = Texels {
            left: 0,
            top: 0,
            right: 1,
            bottom: 1,
        };
        let nearest = params_bytes(placed, ImageFilter::Nearest, one, false, (1, 1));
        let linear = params_bytes(placed, ImageFilter::Linear, one, false, (1, 1));
        assert_eq!(&nearest[24..28], &0.0_f32.to_le_bytes());
        assert_eq!(&linear[24..28], &1.0_f32.to_le_bytes());
    }

    /// **The whole window when the layer is the whole window, and the layer's own
    /// rectangle when it is not** — the arithmetic ADR 0058 is, in the two bytes a host
    /// can check it by: a corner of clip space is ±1, and a rectangle inside the window
    /// is inside those.
    ///
    /// Derived rather than observed: clip space runs −1 to 1 across the target with +1
    /// at the top, so a 640×480 layer at the identity on a 640×480 window is exactly
    /// (−1, 1)…(1, −1) *once the outward pixel is clamped away*, and a 64×32 layer at
    /// (320, 240) starts at 2·319/640 − 1.
    #[test]
    fn the_bound_reaches_the_clip_corners_only_when_the_layer_does() {
        let placed = |bounds| Placed {
            inverse: Affine::IDENTITY,
            bounds,
        };
        let read = |bytes: [u8; 64]| {
            let at = |i: usize| f32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
            [at(32), at(36), at(40), at(44)]
        };
        let whole = params_bytes(
            placed([0.0, 0.0, 640.0, 480.0]),
            ImageFilter::Nearest,
            Texels {
                left: 0,
                top: 0,
                right: 640,
                bottom: 480,
            },
            false,
            (640, 480),
        );
        assert_eq!(read(whole), [-1.0, 1.0, 1.0, -1.0]);
        let inset = params_bytes(
            placed([319.0, 239.0, 385.0, 273.0]),
            ImageFilter::Nearest,
            Texels {
                left: 0,
                top: 0,
                right: 64,
                bottom: 32,
            },
            false,
            (640, 480),
        );
        assert_eq!(
            read(inset),
            [
                2.0 * 319.0 / 640.0 - 1.0,
                1.0 - 2.0 * 239.0 / 480.0,
                2.0 * 385.0 / 640.0 - 1.0,
                1.0 - 2.0 * 273.0 / 480.0,
            ]
        );
    }

    /// **A part of a texture goes up alone, and its edge is not filtered from the texel
    /// beside it** — the presenter half of a column's stand-in carried page by page (the
    /// viewer's ADR 2416).
    ///
    /// One 8×2 texture, red in its left four columns and blue in its right four, is put up
    /// twice under a linear filter at twice its size: its left half at the origin and its
    /// right half four pixels further right than the whole texture would put it, which is a
    /// gap opened between two pages. Every expected value is the texture's own: red over
    /// device columns 0..8, nothing over the opened gap 8..12, blue over 12..20, nothing
    /// past it. Column 7 is the test of the clamp — its centre maps to texel 3.75, where an
    /// unclamped tap takes a quarter of the blue texel beside it — and column 12 is the same
    /// test of the other part's left edge. A whole-texture layer drawn under the first
    /// placement would put blue over 8..16, which is what the part removes.
    #[test]
    fn a_part_of_a_texture_is_drawn_alone_and_filtered_inside_itself() {
        use crate::pipeline::Kind;

        const RED: [u8; 4] = [255, 0, 0, 255];
        const BLUE: [u8; 4] = [0, 0, 255, 255];
        const NOTHING: [u8; 4] = [0, 0, 0, 0];
        let (device, _) = two_devices();
        let (gpu, queue) = device.wgpu();
        let source = layer_texture_of(&device, 8, 2, wgpu::TextureUsages::COPY_DST);
        let texels: Vec<u8> = (0..2)
            .flat_map(|_| (0..8).flat_map(|x| if x < 4 { RED } else { BLUE }))
            .collect();
        queue.write_texture(
            source.as_image_copy(),
            &texels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(8 * 4),
                rows_per_image: None,
            },
            source.size(),
        );
        let (width, height) = (24_u32, 4_u32);
        let target = layer_texture_of(&device, width, height, wgpu::TextureUsages::COPY_SRC);
        let sampler = gpu.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("the presenter's sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let half = |left: u32| Texels {
            left,
            top: 0,
            right: left + 4,
            bottom: 2,
        };
        let layers = [
            Layer {
                texture: &source,
                placement: Affine::scale(2.0, 2.0),
                filter: ImageFilter::Linear,
                within: Some(half(0)),
            },
            Layer {
                texture: &source,
                placement: Affine::scale(2.0, 2.0).then(Affine::translate(4.0, 0.0)),
                filter: ImageFilter::Linear,
                within: Some(half(4)),
            },
        ];
        let binds = bind_layers(
            gpu,
            queue,
            &sampler,
            &device.pipelines().present_layout(),
            &layers,
            (width, height),
        )
        .expect("two parts inside their texture");
        let (pipeline, _) = device
            .pipelines()
            .get(Kind::Present, WARM_FORMAT)
            .expect("llvmpipe compiles the present pass");
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        super::record(gpu, queue, &pipeline, &view, &binds);
        let row = read_row(gpu, queue, &target, 1);
        for (x, pixel) in row.iter().enumerate() {
            let wanted = match x {
                0..8 => RED,
                12..20 => BLUE,
                _ => NOTHING,
            };
            assert_eq!(*pixel, wanted, "device column {x}: {row:?}");
        }
    }

    /// A part past its texture's edge is refused by name, before anything is bound.
    #[test]
    fn a_part_past_the_texture_is_refused() {
        let (device, _) = two_devices();
        let texture = layer_texture(&device);
        let past = Layer {
            texture: &texture,
            placement: Affine::IDENTITY,
            filter: ImageFilter::Nearest,
            within: Some(Texels {
                left: 0,
                top: 0,
                right: 33,
                bottom: 16,
            }),
        };
        assert!(matches!(
            past.check(0, (64, 64)),
            Err(RenderError::LayerRefused {
                index: 0,
                reason: LayerProblem::Within { .. }
            })
        ));
        let empty = Layer {
            within: Some(Texels {
                left: 4,
                top: 0,
                right: 4,
                bottom: 16,
            }),
            ..past
        };
        assert!(
            empty.check(0, (64, 64)).is_err(),
            "an empty part is refused"
        );
    }

    /// A layer texture of a size, carrying `extra` usage beside the contract's two.
    fn layer_texture_of(
        device: &Device,
        width: u32,
        height: u32,
        extra: wgpu::TextureUsages,
    ) -> wgpu::Texture {
        let (gpu, _) = device.wgpu();
        crate::device_objects::texture(
            gpu,
            &wgpu::TextureDescriptor {
                label: Some("a layer"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: WARM_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | extra,
                view_formats: &[],
            },
        )
    }

    /// One row of `texture`'s pixels, read back.
    fn read_row(
        gpu: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        y: u32,
    ) -> Vec<[u8; 4]> {
        let width = texture.width();
        let bytes = width.checked_mul(4).expect("a test texture's row fits u32");
        let padded = bytes.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = crate::device_objects::buffer(
            gpu,
            &wgpu::BufferDescriptor {
                label: Some("present test readback"),
                size: u64::from(padded),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            },
        );
        let mut encoder =
            gpu.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: 0, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        crate::readback::wait_for(gpu, None).expect("the copy completes");
        let mapped = buffer
            .slice(..)
            .get_mapped_range()
            .expect("the buffer is mapped");
        let row = mapped[..bytes as usize]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]])
            .collect();
        drop(mapped);
        buffer.unmap();
        row
    }
}
