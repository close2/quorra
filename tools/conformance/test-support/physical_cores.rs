//! How many physical cores this process may run on: the clock gates' load ceiling (ADR 3959).
//!
//! ADR 0916 puts the ceiling at one runnable task per physical core, because above it a fresh
//! child can no longer be given a core of its own. **The cores counted are the ones this process
//! may run on, not the ones the kernel lists.** The server VM lists 48 CPUs, each its own core, and
//! this user's slice runs on 32 of them; counting all 48 put the ceiling half again above the CPUs
//! a child could be scheduled on, and the launch gate declined no figure for load in a week of
//! trains (review 2346, Q02). So the CPUs are the ones `/proc/self/status`'s `Cpus_allowed_list`
//! names — the affinity mask, which a cgroup's `cpuset` and a `taskset` both narrow — and a core is
//! counted once however many of its hardware threads are in the set. A cgroup's `cpu.max` quota
//! narrows it once more: [`std::thread::available_parallelism`] reads both, and the smaller of the
//! two counts is the one a child meets.
//!
//! Included by `#[path]` from `crates/viewer-ui/tests/launch_path.rs`,
//! `crates/render-raster/tests/turn_path.rs`, and, for the windows' own launches,
//! `crates/viewer-host/tests/toolkit_launch/mod.rs` and `crates/viewer-ui/tests/window_stages.rs`.

use std::collections::BTreeSet;

/// The physical cores among the CPUs this process may run on, no more than
/// [`std::thread::available_parallelism`], or `None` where neither can be read.
pub(crate) fn this_process_may_run_on() -> Option<usize> {
    let parallelism = std::thread::available_parallelism()
        .ok()
        .map(std::num::NonZeroUsize::get);
    ceiling(cores_in_the_affinity_mask(), parallelism)
}

/// The smaller of the cores counted in the affinity mask and the CPUs a quota leaves, each where
/// it was read: the count a child meets.
fn ceiling(cores: Option<usize>, cpus: Option<usize>) -> Option<usize> {
    match (cores, cpus) {
        (Some(cores), Some(cpus)) => Some(cores.min(cpus)),
        (cores, cpus) => cores.or(cpus),
    }
}

/// The CPUs `Cpus_allowed_list` names, or `None` where it is unread.
pub(crate) fn the_cpus_this_process_may_run_on() -> Option<Vec<usize>> {
    std::fs::read_to_string("/proc/self/status")
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("Cpus_allowed_list:"))
        .and_then(|list| cpu_list(list.trim()))
}

/// The physical cores among the CPUs this process may run on, or `None` where they are unread.
fn cores_in_the_affinity_mask() -> Option<usize> {
    let allowed = the_cpus_this_process_may_run_on()?;
    cores_among(&allowed, |cpu| {
        let topology = format!("/sys/devices/system/cpu/cpu{cpu}/topology");
        let core = std::fs::read_to_string(format!("{topology}/core_id")).ok()?;
        let package = std::fs::read_to_string(format!("{topology}/physical_package_id")).ok()?;
        Some((package.trim().to_owned(), core.trim().to_owned()))
    })
}

/// How many physical cores `cpus` fall on, where `placement` answers a CPU's package and core, or
/// `None` for an empty set.
///
/// A core is counted once however many of its hardware threads are in the set. A CPU whose
/// placement is unread is counted as a core of its own, which can only raise the count to the CPU
/// count and never past it.
fn cores_among(
    cpus: &[usize],
    placement: impl Fn(usize) -> Option<(String, String)>,
) -> Option<usize> {
    let mut cores = BTreeSet::new();
    for &cpu in cpus {
        cores.insert(placement(cpu).unwrap_or_else(|| (format!("cpu{cpu}"), String::new())));
    }
    (!cores.is_empty()).then_some(cores.len())
}

/// The CPUs a kernel CPU list names — `0-31`, `0,2,4-7` — or `None` where it is not one.
pub(crate) fn cpu_list(list: &str) -> Option<Vec<usize>> {
    let mut cpus = Vec::new();
    for piece in list
        .split(',')
        .map(str::trim)
        .filter(|piece| !piece.is_empty())
    {
        match piece.split_once('-') {
            Some((low, high)) => {
                let (low, high) = (low.parse::<usize>().ok()?, high.parse::<usize>().ok()?);
                if high < low {
                    return None;
                }
                cpus.extend(low..=high);
            }
            None => cpus.push(piece.parse().ok()?),
        }
    }
    (!cpus.is_empty()).then_some(cpus)
}

#[cfg(test)]
mod tests {
    use super::{ceiling, cores_among, cpu_list};

    /// The list shapes the kernel writes: ranges, singles, and the two mixed.
    #[test]
    fn a_cpu_list_reads_ranges_and_singles() {
        assert_eq!(cpu_list("0-3"), Some(vec![0, 1, 2, 3]));
        assert_eq!(cpu_list("0,2,4-5"), Some(vec![0, 2, 4, 5]));
        assert_eq!(cpu_list("7"), Some(vec![7]));
        assert_eq!(cpu_list(""), None);
        assert_eq!(cpu_list("3-1"), None);
        assert_eq!(cpu_list("a"), None);
    }

    /// **A core is counted once however many of its threads are in the set**, and a CPU whose
    /// placement is unread is a core of its own: eight CPUs, two threads to a core on two packages,
    /// one CPU's placement unread.
    #[test]
    fn the_cores_counted_are_the_distinct_placements_of_the_cpus_in_the_set() {
        // CPU n is thread n % 2 of core (n / 2) % 2 on package n / 4; CPU 7's placement is unread.
        let placement =
            |cpu: usize| (cpu != 7).then(|| ((cpu / 4).to_string(), ((cpu / 2) % 2).to_string()));
        assert_eq!(cores_among(&[0, 1, 2, 3, 4, 5, 6, 7], placement), Some(5));
        assert_eq!(
            cores_among(&[0, 1], placement),
            Some(1),
            "two threads, one core"
        );
        assert_eq!(cores_among(&[0, 2, 4, 6], placement), Some(4));
        assert_eq!(cores_among(&[], placement), None);
    }

    /// **The ceiling is no more than the CPUs this process may run on** (review 2346, Q02): a core
    /// count past what a quota leaves is a ceiling a child cannot be scheduled under, and either
    /// count stands alone where the other is unread.
    #[test]
    fn the_ceiling_is_the_smaller_of_the_cores_and_the_cpus_a_quota_leaves() {
        assert_eq!(ceiling(Some(32), Some(48)), Some(32));
        assert_eq!(ceiling(Some(32), Some(8)), Some(8));
        assert_eq!(ceiling(None, Some(8)), Some(8));
        assert_eq!(ceiling(Some(32), None), Some(32));
        assert_eq!(ceiling(None, None), None);
    }
}
