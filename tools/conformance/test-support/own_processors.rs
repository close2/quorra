//! The processors `tools/daily-clocks.sh` hands a clock walk, and how busy they are (ADR 9805).
//!
//! The daily clock run walks on the processors no other account's cpuset reaches, while another
//! account may be building on the rest of the machine. `/proc/loadavg` is the whole machine's, so a
//! walk that read it there would decline every figure for a load that cannot reach it. Where the
//! script hands the walk its processors, the load is how many of them were busy over a short
//! interval of `/proc/stat`, and the ceiling is the one the script itself judged them by — handed
//! over rather than derived twice, so that the walk never declines what the script allowed.
//!
//! **What this does not see is shared by the whole machine**: the last-level cache, the memory and
//! the disk. The walks' own calibration and disk probes are what read those.
//!
//! Included by `#[path]`, beside `physical_cores.rs`, from `crates/viewer-ui/tests/launch_path.rs`,
//! `crates/render-raster/tests/turn_path.rs`, and, for the windows' own launches,
//! `crates/viewer-host/tests/toolkit_launch/mod.rs` and `crates/viewer-ui/tests/window_stages.rs`.

use std::time::Duration;

use super::physical_cores::{cpu_list, the_cpus_this_process_may_run_on};

/// The kernel CPU list the walk was started on, set by `tools/daily-clocks.sh`.
const PROCESSORS: &str = "PDFVIEWER_CLOCK_PROCESSORS";

/// How many of them may be busy with something else, set beside it.
const BUSY_CEILING: &str = "PDFVIEWER_CLOCK_BUSY_CEILING";

/// How long one reading watches the processors: twenty-five of the kernel's hundredths of a second
/// on each, taken before and after every timed child and never while one runs.
const INTERVAL: Duration = Duration::from_millis(250);

/// The processors a walk was handed, and the ceiling on how many of them may be busy.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Handed {
    /// The processors as the script spelled them.
    pub(crate) list: String,
    /// The most of them that may be busy for a figure to be judged.
    pub(crate) ceiling: f64,
    cpus: Vec<usize>,
}

/// The processors this run was handed, or `None` where it was handed none — or runs outside them,
/// in which case how busy they are says nothing of it and the whole machine's load is read.
pub(crate) fn handed() -> Option<&'static Handed> {
    static HANDED: std::sync::OnceLock<Option<Handed>> = std::sync::OnceLock::new();
    HANDED
        .get_or_init(|| {
            read(
                &std::env::var(PROCESSORS).ok()?,
                &std::env::var(BUSY_CEILING).ok()?,
                &the_cpus_this_process_may_run_on()?,
            )
        })
        .as_ref()
}

/// The two variables read, where they are well formed and `allowed` is inside the processors named.
fn read(list: &str, ceiling: &str, allowed: &[usize]) -> Option<Handed> {
    let cpus = cpu_list(list)?;
    let ceiling = ceiling.parse::<f64>().ok().filter(|it| it.is_finite())?;
    allowed
        .iter()
        .all(|cpu| cpus.contains(cpu))
        .then(|| Handed {
            list: list.to_owned(),
            ceiling,
            cpus,
        })
}

impl Handed {
    /// How many of these processors were busy, on average, over [`INTERVAL`]; infinity where
    /// `/proc/stat` does not say, which declines the figure.
    pub(crate) fn busy(&self) -> f64 {
        let stat = || std::fs::read_to_string("/proc/stat").unwrap_or_default();
        let before = stat();
        // The interval *is* the measurement, not a wait for anything to happen.
        std::thread::sleep(INTERVAL);
        busy_between(&before, &stat(), &self.cpus).unwrap_or(f64::INFINITY)
    }
}

/// How many of `cpus` were busy between two readings of `/proc/stat`, or `None` where either lacks
/// one of them or no time passed.
fn busy_between(before: &str, after: &str, cpus: &[usize]) -> Option<f64> {
    let (mut idle, mut all) = (0_u64, 0_u64);
    for &cpu in cpus {
        let (idle_before, all_before) = ticks(before, cpu)?;
        let (idle_after, all_after) = ticks(after, cpu)?;
        idle = idle.saturating_add(idle_after.saturating_sub(idle_before));
        all = all.saturating_add(all_after.saturating_sub(all_before));
    }
    let share = |ticks: u64| u32::try_from(ticks).ok().map(f64::from);
    let count = u32::try_from(cpus.len()).ok().map(f64::from)?;
    (all > 0)
        .then(|| Some(count * (1.0 - share(idle)? / share(all)?)))
        .flatten()
}

/// One processor's idle ticks and all its ticks since boot. `iowait` is idle; time the hypervisor
/// took is not, because a child could not have had it. The two `guest` columns after the eighth are
/// already inside `user` and `nice`.
fn ticks(stat: &str, cpu: usize) -> Option<(u64, u64)> {
    let name = format!("cpu{cpu}");
    let line = stat
        .lines()
        .find(|line| line.split_whitespace().next() == Some(name.as_str()))?;
    let fields: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(|field| field.parse().ok())
        .collect::<Option<_>>()?;
    let idle = fields.get(3)?.saturating_add(*fields.get(4)?);
    Some((idle, fields.iter().sum()))
}

#[cfg(test)]
mod tests {
    use super::{busy_between, read};

    /// **A reading is about the walk only while the walk runs on the processors named**: a mask
    /// that reaches past them, a list that is not one and a ceiling that is not a number hand over
    /// nothing.
    #[test]
    fn processors_are_handed_over_only_to_a_walk_that_runs_on_them() {
        let handed = read("0-3", "1", &[0, 1, 2, 3]).expect("well formed, and the walk is on them");
        assert_eq!((handed.list.as_str(), handed.ceiling), ("0-3", 1.0));
        assert_eq!(read("0-3", "1", &[2, 3, 4]), None);
        assert_eq!(read("all", "1", &[0]), None);
        assert_eq!(read("0-3", "", &[0]), None);
        assert_eq!(read("0-3", "inf", &[0]), None);
    }

    /// Two processors over a hundred ticks each: one worked for sixty of them and lost ten to the
    /// hypervisor, the other idled and waited for a disk. A third, busy throughout, is not asked
    /// about.
    #[test]
    fn the_busy_processors_are_counted_over_the_ones_asked_about() {
        let before = "cpu  9 9 9 9 9 9 9 9 0 0\ncpu0 100 0 0 50 0 0 0 0 0 0\n\
                      cpu1 10 0 0 90 0 0 0 0 0 0\ncpu10 0 0 0 0 0 0 0 0 0 0\n";
        let after = "cpu  9 9 9 9 9 9 9 9 0 0\ncpu0 140 0 20 80 0 0 0 10 40 0\n\
                     cpu1 10 0 0 150 40 0 0 0 0 0\ncpu10 100 0 0 0 0 0 0 0 0 0\n";
        let busy = busy_between(before, after, &[0, 1]).expect("both readings hold both");
        assert!((busy - 0.7).abs() < 1e-9, "{busy}");
        assert_eq!(busy_between(before, after, &[0, 2]), None, "one is unread");
        assert_eq!(
            busy_between(before, before, &[0, 1]),
            None,
            "no time passed"
        );
    }
}
