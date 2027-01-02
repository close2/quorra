//! This process's worker as the system lists it, and the end of it that no answer precedes.
//!
//! Shared by the tests of what a host does about a worker that dies. The worker is found as this
//! process's one child of its name, so a test that uses this runs one at a time.

/// The process id of this process's worker.
pub(crate) fn the_worker() -> u32 {
    *workers().first().expect("a worker is running")
}

/// Those of all there are.
pub(crate) fn workers() -> Vec<u32> {
    let me = std::process::id();
    std::fs::read_dir("/proc")
        .expect("/proc lists the processes")
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| {
            // `pid (name) state parent …`.
            std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
                let mut after = stat.rsplit(')').next().unwrap_or_default().split(' ');
                stat.contains("(pdf-view-worker)")
                    && !matches!(after.nth(1), Some("Z"))
                    && after.next() == Some(&me.to_string())
            })
        })
        .collect()
}

/// Ends it as a ceiling or a panic would: with no answer.
pub(crate) fn kill(pid: u32) {
    let killed = std::process::Command::new("kill")
        .args(["-9", &pid.to_string()])
        .status()
        .expect("kill runs");
    assert!(killed.success());
}
