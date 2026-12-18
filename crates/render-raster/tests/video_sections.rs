//! The video conversion is device work in a frame section of its own (review 2475, R07; ADR 8560).
//!
//! Every frame, upload and present opens a section through `raster_gpu`; the conversion records,
//! submits and waits through the device's own handles, which open none, so it was inside the
//! device's lifetime section and no other: the lock log recorded none of its holds and a clock gate
//! could not start inside it (ADR 2664). This file's hook records each section begun, and takes the
//! shared adapter's lock as the tree's own hook does, so the test holds the device as every other.

#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;

use std::sync::Mutex;

use pdf_render::video::{Conversion, Planes, Signal};
use raster_gpu::{DeviceWork, Section, SectionHook};
use render_raster::QuorraRasterizer;

/// Every section begun, in order.
static BEGUN: Mutex<Vec<DeviceWork>> = Mutex::new(Vec::new());

/// Records each section, and holds the shared adapter's lock across a hardware one.
struct Recording;

impl SectionHook for Recording {
    fn begin(&self, section: Section) {
        BEGUN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(section.work);
        if section.device_type != raster_gpu::wgpu::DeviceType::Cpu {
            gpu_lock::enter("video sections");
        }
    }

    fn end(&self, section: Section) {
        if section.device_type != raster_gpu::wgpu::DeviceType::Cpu {
            gpu_lock::leave();
        }
    }
}

/// The frame sections begun since `from`.
fn frames_since(from: usize) -> usize {
    BEGUN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .skip(from)
        .filter(|work| **work == DeviceWork::Frame)
        .count()
}

fn begun() -> usize {
    BEGUN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .len()
}

#[test]
fn each_conversion_is_told_as_one_frame_section() {
    assert!(
        raster_gpu::install_section_hook(Box::new(Recording)).is_ok(),
        "this binary's hook is the first and only one"
    );
    let mut device = QuorraRasterizer::new_headless()
        .unwrap_or_else(|error| panic!("no adapter for raster: {error} — this test does not skip"));
    let (width, height) = (64_u32, 36_u32);
    let chroma = (width.div_ceil(2) * height.div_ceil(2)) as usize;
    let (y, cb, cr) = (
        vec![120_u8; (width * height) as usize],
        vec![90_u8; chroma],
        vec![160_u8; chroma],
    );
    let planes = Planes {
        width,
        height,
        y: &y,
        cb: &cb,
        cr: &cr,
    };
    let conversion = Conversion::for_signal(Signal::default(), height).expect("drawn");

    let from = begun();
    device
        .convert_picture(&planes, &conversion)
        .unwrap_or_else(|error| panic!("converted: {error}"));
    assert_eq!(frames_since(from), 1, "the read-back conversion");

    let mut sink = device.video_sink();
    let from = begun();
    sink.convert(&planes, &conversion)
        .unwrap_or_else(|error| panic!("kept: {error}"));
    assert_eq!(frames_since(from), 1, "the kept conversion");
    let from = begun();
    sink.read_back()
        .unwrap_or_else(|error| panic!("read back: {error}"));
    assert_eq!(frames_since(from), 1, "the kept picture's read-back");
    drop(sink);
}
