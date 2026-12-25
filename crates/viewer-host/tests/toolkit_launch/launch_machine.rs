//! The machine a window's launch is measured on: a display of the harness's own, the cores a
//! launch is pinned to, the load it is judged under, and what a run under that load comes to.
//!
//! Its own file so that every window harness takes the same four, rather than a copy each:
//! `toolkit_launch` for `quorra-gtk` and `quorra-qt`, and `viewer-ui`'s `tests/window_stages.rs`
//! for `quorra`'s own window (ADR 6238). Each includes it by path beside `x_lock.rs`, and beside the
//! two files of `tools/conformance/test-support` that `launch_path` and `turn_path` read the load
//! and its ceiling from, `own_processors.rs` and `physical_cores.rs`.

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::{own_processors, physical_cores, x_lock};

/// An `Xvfb` this harness started, on a display nobody else holds, stopped when dropped.
#[derive(Debug)]
pub(crate) struct Display {
    server: Child,
    /// The display's name, as `DISPLAY` spells it.
    pub(crate) name: String,
    number: u32,
}

impl Display {
    /// Starts a server on the first display number from 160 whose lock file is absent or a gone
    /// server's of this user (`x_lock::free`, ADR 2317), and keeps it only once the lock names
    /// this server's own pid (trap 181).
    pub(crate) fn start() -> Result<Self, String> {
        for number in 160..260_u32 {
            if !x_lock::free(number) {
                continue;
            }
            let lock = x_lock::lock(number);
            let name = format!(":{number}");
            let server = Command::new("Xvfb")
                .args([
                    name.as_str(),
                    "-screen",
                    "0",
                    "1400x1100x24",
                    "-nolisten",
                    "tcp",
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|error| {
                    format!("Xvfb would not start ({error}); this gate needs it installed")
                })?;
            let mut display = Self {
                server,
                name,
                number,
            };
            let began = Instant::now();
            while began.elapsed() < Duration::from_secs(5) {
                if let Ok(held) = std::fs::read_to_string(&lock) {
                    if held.trim().parse::<u32>().ok() == Some(display.server.id()) {
                        return Ok(display);
                    }
                    // Another server took the number between the look and the start.
                    if !held.trim().is_empty() {
                        break;
                    }
                }
                if display.server.try_wait().ok().flatten().is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            display.stop();
        }
        Err("no display from :160 to :259 could be taken".to_owned())
    }

    /// Stops the server with `TERM`, so that it removes its lock and socket (ADR 2317); a server
    /// that has already gone has nothing left to stop.
    fn stop(&mut self) {
        x_lock::stop(&mut self.server, self.number);
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The CPUs this machine runs fastest on, as `taskset -c` spells them, where it has two classes
/// of them and `taskset` is installed, chosen among the CPUs this process may run on —
/// `launch_path`'s `the_performance_cores`, for its reason.
pub(crate) fn the_performance_cores() -> Option<String> {
    let mut speeds: Vec<(usize, u64)> = Vec::new();
    let allowed = physical_cores::the_cpus_this_process_may_run_on();
    for cpu in 0..1024_usize {
        if allowed
            .as_ref()
            .is_some_and(|allowed| !allowed.contains(&cpu))
        {
            continue;
        }
        let path = format!("/sys/devices/system/cpu/cpu{cpu}/cpufreq/cpuinfo_max_freq");
        let Ok(text) = std::fs::read_to_string(&path) else {
            break;
        };
        speeds.push((cpu, text.trim().parse().ok()?));
    }
    let fastest = speeds.iter().map(|&(_, speed)| speed).max()?;
    if speeds.iter().all(|&(_, speed)| speed == fastest) {
        return None;
    }
    Command::new("taskset")
        .arg("--version")
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    let cores: Vec<String> = speeds
        .iter()
        .filter(|&&(_, speed)| speed == fastest)
        .map(|&(cpu, _)| cpu.to_string())
        .collect();
    Some(cores.join(","))
}

/// The load a run is judged under, read before its launches and after them, and what it may be.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Load {
    before: f64,
    after: f64,
    ceiling: f64,
}

/// What a run comes to once every figure has been held to its band.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Every figure was judged or had no band, one at least was judged, and none was outside.
    Held,
    /// A figure was outside its band, or was not printed at all: the failures, as one sentence.
    Moved(String),
    /// Nothing failed and nothing was judged, which is not a pass (ADR 3958): why.
    NotJudged(String),
}

impl Load {
    /// The load before the launches, `after` not yet read.
    pub(crate) fn before_the_launches() -> Self {
        Self {
            before: now(),
            after: f64::INFINITY,
            ceiling: the_load_ceiling(),
        }
    }

    /// The same run, its launches over.
    pub(crate) fn and_after_them(self) -> Self {
        Self {
            after: now(),
            ..self
        }
    }

    /// Whether the machine was quiet enough at both ends for a clock to be about the program.
    pub(crate) fn is_quiet(&self) -> bool {
        self.before <= self.ceiling && self.after <= self.ceiling
    }

    /// The load, in words, and whether the run is judged under it: the line each harness prints
    /// before its figures.
    pub(crate) fn whether_judged(&self) -> String {
        let judged = if self.is_quiet() {
            "judged"
        } else {
            "above the ceiling, so printed and NOT JUDGED"
        };
        format!("{}, {judged}", self.said())
    }

    /// The two readings and the ceiling, in words.
    fn said(&self) -> String {
        format!(
            "load {:.2} before and {:.2} after, against {}{}",
            self.before,
            self.after,
            self.ceiling,
            own_processors::handed().map_or_else(String::new, |handed| format!(
                " busy of processors {}",
                handed.list
            )),
        )
    }

    /// The verdict each of the run's figures is printed with where none may be judged — the load was
    /// over the ceiling, or `no_set`, this walk's processors have no full set of bands (ADR 10074) —
    /// or `None` where they are held to their bands.
    pub(crate) fn declines(&self, no_set: Option<&str>) -> Option<String> {
        if !self.is_quiet() {
            return Some("not judged".to_owned());
        }
        no_set.map(|why| format!("not judged ({why})"))
    }

    /// What the run comes to: `judged` figures were held to a band, `failures` is what each one
    /// outside its band, or not printed, has to say, and `no_set` is as [`Self::declines`] takes it.
    pub(crate) fn verdict(
        &self,
        judged: usize,
        failures: &[String],
        no_set: Option<&str>,
    ) -> Verdict {
        if !failures.is_empty() {
            return Verdict::Moved(failures.join("; "));
        }
        if judged > 0 {
            return Verdict::Held;
        }
        Verdict::NotJudged(if self.is_quiet() {
            no_set.map_or_else(
                || "no figure has a band on this machine".to_owned(),
                |why| format!("every figure is printed and none judged: {why}"),
            )
        } else {
            format!(
                "{}, so every figure is printed and none judged",
                self.said()
            )
        })
    }
}

/// One figure as a row of a Markdown table behind the prefix `clock row: `, the line
/// `tools/daily-clocks.sh` copies into the day's record, as `launch_path` and `turn_path` print
/// theirs: the walk, the figure, its value or `?` where none was taken, its band where the machine
/// has one, and the verdict.
pub(crate) fn clock_row(
    walk: &str,
    figure: &str,
    value: Option<f64>,
    band: Option<(f64, f64)>,
    verdict: &str,
) {
    let band = band.map_or_else(
        || "none".to_owned(),
        |(low, high)| format!("{low:.2} .. {high:.2}"),
    );
    let value = value.map_or_else(|| "?".to_owned(), |value| format!("{value:.2} ms"));
    println!("clock row: | {walk} | {figure} | {value} | {band} | {verdict} |");
}

/// Says that `count` clock rows were printed and that no more follow: what tells the day's record a
/// run that finished from one that stopped between two of them (ADR 9943).
pub(crate) fn every_clock_row_is_printed(count: usize) {
    println!("clock rows printed: {count}");
}

/// The load above which a run is not judged: the ceiling `tools/daily-clocks.sh` hands over with
/// the processors it starts a walk on (ADR 9805), and else one runnable task for each physical core
/// this process may run on (`launch_path`'s ceiling, ADR 3959).
fn the_load_ceiling() -> f64 {
    if let Some(handed) = own_processors::handed() {
        return handed.ceiling;
    }
    physical_cores::this_process_may_run_on()
        .and_then(|cores| u32::try_from(cores).ok())
        .map_or(f64::INFINITY, f64::from)
}

/// How many of the processors handed to this run are busy, and where it was handed none the
/// one-minute load average, or infinity where the kernel does not say — which declines.
fn now() -> f64 {
    if let Some(handed) = own_processors::handed() {
        return handed.busy();
    }
    std::fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|text| text.split_whitespace().next()?.parse().ok())
        .unwrap_or(f64::INFINITY)
}

#[cfg(test)]
mod tests {
    use super::{Load, Verdict, the_load_ceiling};

    /// **A run over the ceiling with nothing wrong is not a pass**, whichever end was over it; the
    /// same run on a quiet machine is, and a failure is a failure under any load (ADR 9782).
    #[test]
    fn a_run_that_judged_nothing_is_not_held() {
        let quiet = Load {
            before: 1.0,
            after: 2.0,
            ceiling: 4.0,
        };
        assert_eq!(quiet.verdict(3, &[], None), Verdict::Held);
        for busy in [
            Load {
                before: 40.0,
                ..quiet
            },
            Load {
                after: 40.0,
                ..quiet
            },
        ] {
            assert!(!busy.is_quiet());
            let Verdict::NotJudged(why) = busy.verdict(0, &[], None) else {
                panic!("{busy:?} was judged");
            };
            assert!(why.contains("40.00"), "{why}");
            assert_eq!(
                busy.verdict(0, &["a figure nobody printed".to_owned()], None),
                Verdict::Moved("a figure nobody printed".to_owned())
            );
        }
        assert_eq!(
            quiet.verdict(0, &[], None),
            Verdict::NotJudged("no figure has a band on this machine".to_owned())
        );
    }

    /// **A quiet run whose processors have no set of bands is not a pass and says why**; the load is
    /// named first where it is over, because such a run is no reading for a set either (ADR 10074).
    #[test]
    fn a_run_without_a_set_for_its_processors_says_so() {
        let quiet = Load {
            before: 1.0,
            after: 2.0,
            ceiling: 4.0,
        };
        let why = Some("no bands taken here yet");
        assert_eq!(quiet.declines(None), None);
        assert_eq!(
            quiet.declines(why),
            Some("not judged (no bands taken here yet)".to_owned())
        );
        let Verdict::NotJudged(said) = quiet.verdict(0, &[], why) else {
            panic!("a run without bands was judged");
        };
        assert!(said.contains("no bands taken here yet"), "{said}");
        let busy = Load {
            before: 40.0,
            ..quiet
        };
        assert_eq!(busy.declines(why), Some("not judged".to_owned()));
        let Verdict::NotJudged(said) = busy.verdict(0, &[], why) else {
            panic!("a busy run was judged");
        };
        assert!(said.contains("40.00"), "{said}");
    }

    /// The ceiling is never more tasks than this process has processors to run them on: the kernel
    /// lists every processor of the machine, and this account may run on fewer.
    #[test]
    fn the_ceiling_is_inside_the_processors_this_process_may_run_on() {
        let Ok(processors) = std::thread::available_parallelism() else {
            return;
        };
        let processors = u32::try_from(processors.get()).map_or(f64::INFINITY, f64::from);
        assert!(
            the_load_ceiling() <= processors,
            "{} against {processors}",
            the_load_ceiling()
        );
    }
}
