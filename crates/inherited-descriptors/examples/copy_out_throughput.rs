//! How fast the host copies a slot out of a stream's ring: [`Reader::copy_out`] over a shared
//! mapping that a [`Writer`] filled, in the slot sizes the ring carries (ADR 8213).
//!
//! The ring moves a frame by one write in place in the worker and one copy out in the host
//! (`confined_transport::ring`); the copy out is the only step of the ring that touches each byte
//! on the host's side, and it is the step ADR 8213 changed, so its rate is the ring's throughput as
//! the host sees it. Both mappings are made in this one process over one `tmpfs` file, which is the
//! same shared-memory kind of page a `memfd` is; no second process is needed to measure a copy.
//!
//! Each case moves `VOLUME` bytes through a ring of `SLOTS` slots, one slot at a time into one
//! reused buffer (so the allocator is not measured), and is timed `RUNS` times; the median and the
//! fastest and slowest runs are printed in GB/s. One case starts every copy three bytes into its
//! slot and ends five bytes short, so the copy's unaligned head and tail are in the measurement.
//!
//! ```text
//! CARGO_INCREMENTAL=0 cargo run --release -p inherited-descriptors --example copy_out_throughput
//! ```

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    measure::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {
    println!("the ring's shared mapping is Linux's (ADR 3515): nothing to measure here");
}

#[cfg(target_os = "linux")]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "sizes and counts from the constant cases below, none past a gibibyte"
)]
mod measure {
    use std::io;
    use std::os::fd::AsRawFd as _;
    use std::time::Instant;

    use inherited_descriptors::shared_mapping::{Reader, Writer};

    /// Bytes each case moves per run.
    pub(crate) const VOLUME: usize = 1 << 30;
    /// Slots in each case's ring, as `confined_transport::ring::Shape` sizes a small ring.
    pub(crate) const SLOTS: usize = 4;
    /// Timed runs of each case.
    pub(crate) const RUNS: usize = 9;

    /// One case: the slot's length, and where in the slot each copy starts and how much of it it
    /// takes.
    struct Case {
        name: &'static str,
        slot_len: usize,
        start: usize,
        length: usize,
    }

    /// A 1080p RGBA frame, the frame RFC 0012 section 5.1 measured.
    const FRAME: usize = 1920 * 1080 * 4;

    const CASES: [Case; 5] = [
        Case {
            name: "1080p RGBA frame",
            slot_len: FRAME,
            start: 0,
            length: FRAME,
        },
        Case {
            name: "1 MiB",
            slot_len: 1 << 20,
            start: 0,
            length: 1 << 20,
        },
        Case {
            name: "64 KiB",
            slot_len: 1 << 16,
            start: 0,
            length: 1 << 16,
        },
        Case {
            name: "4 KiB",
            slot_len: 1 << 12,
            start: 0,
            length: 1 << 12,
        },
        Case {
            name: "64 KiB, 3 in, 5 short",
            slot_len: 1 << 16,
            start: 3,
            length: (1 << 16) - 8,
        },
    ];

    pub(crate) fn run() -> io::Result<()> {
        println!("{VOLUME} bytes a run, {RUNS} runs a case, {SLOTS} slots");
        for case in &CASES {
            let rates = rates(case)?;
            let median = rates.get(rates.len() / 2).copied().unwrap_or(f64::NAN);
            let slowest = rates.first().copied().unwrap_or(f64::NAN);
            let fastest = rates.last().copied().unwrap_or(f64::NAN);
            println!(
                "{:<24} median {median:6.2} GB/s  (slowest {slowest:6.2}, fastest {fastest:6.2})",
                case.name
            );
        }
        Ok(())
    }

    /// The case's rate in each run, in GB/s, sorted from slowest to fastest.
    fn rates(case: &Case) -> io::Result<Vec<f64>> {
        let total = case.slot_len * SLOTS;
        let directory = std::path::Path::new("/dev/shm");
        let path = directory.join(format!("copy-out-throughput-{}", std::process::id()));
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)?;
        // The name is not needed once the file is open; the mappings hold the pages.
        std::fs::remove_file(&path)?;
        file.set_len(u64::try_from(total).map_err(io::Error::other)?)?;

        let mut writer = Writer::map_populated(file.as_raw_fd(), total)?;
        let region = writer
            .region_mut(0, total)
            .ok_or_else(|| io::Error::other("the writer's mapping is shorter than its object"))?;
        for (at, byte) in region.iter_mut().enumerate() {
            *byte = u8::try_from(at % 251).unwrap_or(0);
        }
        let reader = Reader::map_populated(std::os::fd::AsFd::as_fd(&file), total)?;

        let copies = VOLUME / case.length;
        let mut into = vec![0u8; case.length];
        let mut rates = Vec::with_capacity(RUNS);
        for _ in 0..RUNS {
            let began = Instant::now();
            for copy in 0..copies {
                let offset = (copy % SLOTS) * case.slot_len + case.start;
                if !reader.copy_out(offset, &mut into) {
                    return Err(io::Error::other("a slot outside the mapping"));
                }
                std::hint::black_box(&into);
            }
            let seconds = began.elapsed().as_secs_f64();
            #[expect(
                clippy::cast_precision_loss,
                reason = "a byte count below 2^31 is exact in an f64"
            )]
            let moved = (copies * case.length) as f64;
            rates.push(moved / seconds / 1e9);
        }
        rates.sort_by(f64::total_cmp);
        Ok(rates)
    }
}
