//! The confined start's bands (ADR 5223): what each stage of a warm worker start may take on a
//! named machine, in [`BAND_FILE`], and the judgement of a start's [`StartTimes`] against them.
//!
//! A start is a clock, and a clock is a claim about a machine, so each machine has a row of its
//! own, as `doc/checks/launch-path.toml`'s clock bands do, and a machine with no row is not judged
//! against another's. A row's band is `doc/checks/launch-path.toml`'s clock rule over the warm
//! starts it was taken from: the smallest × 0.85 to the largest × 1.20. A first start of a newly
//! linked program is not judged: the system's antivirus reads the image once (ADR 5198).
//!
//! **What is judged is the [`median`] of the warm starts a run gives, figure by figure**, and not
//! each start: one slow start on a shared runner is the pool's spread rather than the worker's, and
//! the middle of the starts is what moves when the worker does (`doc/questions/A2223`, ADR 6190).
//!
//! **Only a figure above its band fails.** One under it says which machine of the pool the run was
//! given and names no slowdown, so it is printed as below its band and holds
//! (`doc/questions/A2697`, ADR 9679).
//!
//! The file's shape is that file's: comment lines, `[[machine]]` opening a row, `name = "…"`,
//! one `figure = low .. high` or `figure = none` line per figure, and `why = "…"`. A key the file
//! does not know, a row without a name or a figure missing from a row is an error, so a row
//! cannot be judged half-read.

use super::StartTimes;

/// Where the bands are, from the workspace's root.
pub const BAND_FILE: &str = "doc/checks/print-start.toml";

/// The figures a row bands, in the order a row states them: the container's profile made or found,
/// the process created (the profile included), and its hello.
pub const FIGURES: [&str; 3] = ["profile_ms", "created_ms", "hello_ms"];

/// A clock band in milliseconds, both ends included.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    /// The least the figure was expected to be: a figure under it is said and holds.
    pub low: f64,
    /// The most the figure may be.
    pub high: f64,
}

/// One machine's row.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The machine's name, as the judge is given it.
    pub name: String,
    /// Each of [`FIGURES`]' band in order, or `None` where the row states `none`: not yet taken.
    pub bands: [Option<Band>; 3],
}

/// What a band file said that is not a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BandError(pub String);

impl std::fmt::Display for BandError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for BandError {}

/// One figure of one start, judged.
#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    /// One of [`FIGURES`].
    pub figure: &'static str,
    /// What the start took, in milliseconds.
    pub milliseconds: f64,
    /// The row's band, or `None` where the row has not taken one.
    pub band: Option<Band>,
}

impl Verdict {
    /// Whether the figure is no slower than its band allows; a figure with no band is not judged.
    #[must_use]
    pub fn holds(&self) -> bool {
        self.band.is_none_or(|band| self.milliseconds <= band.high)
    }
}

impl std::fmt::Display for Verdict {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let figure = self.figure;
        let taken = self.milliseconds;
        match self.band {
            Some(band) if self.milliseconds < band.low => write!(
                formatter,
                "{figure} {taken:.3} below its band {} .. {}, which holds",
                band.low, band.high
            ),
            Some(band) if self.holds() => write!(
                formatter,
                "{figure} {taken:.3} in {} .. {}",
                band.low, band.high
            ),
            Some(band) => write!(
                formatter,
                "{figure} {taken:.3} ABOVE its band {} .. {}",
                band.low, band.high
            ),
            None => write!(
                formatter,
                "{figure} {taken:.3} (no band taken on this machine)"
            ),
        }
    }
}

/// A figure as a row has stated it so far: not yet (`None`), `none`, or a band.
type Stated = Option<Option<Band>>;

/// The rows of a band file.
///
/// # Errors
///
/// [`BandError`] naming the line that is not of the file's shape, a row with no name, or a row
/// that lacks a figure.
pub fn parse(text: &str) -> Result<Vec<Row>, BandError> {
    let mut rows: Vec<(Option<String>, [Stated; 3])> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let number = index.saturating_add(1);
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[machine]]" {
            rows.push((None, [None; 3]));
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(BandError(format!(
                "line {number} is not `key = value`: {line}"
            )));
        };
        let (key, value) = (key.trim(), value.trim());
        let Some((name, bands)) = rows.last_mut() else {
            return Err(BandError(format!(
                "line {number} is outside a [[machine]] row"
            )));
        };
        if key == "name" {
            *name = Some(quoted(value, number)?);
        } else if key == "why" {
            quoted(value, number)?;
        } else if let Some(at) = FIGURES.iter().position(|figure| *figure == key) {
            bands[at] = Some(band(value, number)?);
        } else {
            return Err(BandError(format!(
                "line {number}: no figure is named {key:?}"
            )));
        }
    }
    rows.into_iter()
        .map(|(name, bands)| {
            let name = name.ok_or_else(|| BandError("a [[machine]] row has no name".to_owned()))?;
            let mut taken = [None; 3];
            for (at, band) in bands.into_iter().enumerate() {
                taken[at] = band.ok_or_else(|| {
                    BandError(format!("the row {name:?} states no {}", FIGURES[at]))
                })?;
            }
            Ok(Row { name, bands: taken })
        })
        .collect()
}

/// `times` judged against `row`, one verdict per figure in [`FIGURES`]' order.
#[must_use]
pub fn judge(row: &Row, times: &StartTimes) -> [Verdict; 3] {
    let taken =
        [times.profile, times.created, times.hello].map(|duration| duration.as_secs_f64() * 1000.0);
    std::array::from_fn(|at| Verdict {
        figure: FIGURES[at],
        milliseconds: taken[at],
        band: row.bands[at],
    })
}

/// The median of `starts`, each figure taken on its own: the middle start's where their number is
/// odd and the mean of the two middle ones where it is even, so that two starts are judged by their
/// mean. `None` where there is no start.
///
/// Figure by figure rather than the start whose `created` is the middle one, because each figure is
/// banded on its own and a start slow in one stage is not slow in the others (ADR 6190).
#[must_use]
pub fn median(starts: &[StartTimes]) -> Option<StartTimes> {
    let middle = |figure: fn(&StartTimes) -> std::time::Duration| {
        let mut taken: Vec<std::time::Duration> = starts.iter().map(figure).collect();
        taken.sort_unstable();
        let upper = *taken.get(taken.len() / 2)?;
        if taken.len() % 2 == 1 {
            return Some(upper);
        }
        // An even count has an upper middle at `len / 2` and a lower one just before it.
        let lower = *taken.get((taken.len() / 2).checked_sub(1)?)?;
        // Half the gap added to the lower, which cannot overflow where a sum could: the two are
        // sorted, so the gap is not negative.
        lower.checked_add(upper.checked_sub(lower)?.checked_div(2)?)
    };
    Some(StartTimes {
        profile: middle(|start| start.profile)?,
        created: middle(|start| start.created)?,
        hello: middle(|start| start.hello)?,
    })
}

fn quoted(value: &str, number: usize) -> Result<String, BandError> {
    value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .map(str::to_owned)
        .ok_or_else(|| BandError(format!("line {number}: {value} is not a quoted string")))
}

fn band(value: &str, number: usize) -> Result<Option<Band>, BandError> {
    if value == "none" {
        return Ok(None);
    }
    let shape = || {
        BandError(format!(
            "line {number}: {value} is not `low .. high` or `none`"
        ))
    };
    let (low, high) = value.split_once("..").ok_or_else(shape)?;
    // The value's text is carried, which says everything the float parser's refusal does.
    let low: f64 = low.trim().parse().map_err(|_| shape())?;
    let high: f64 = high.trim().parse().map_err(|_| shape())?;
    if low.is_finite() && high.is_finite() && low <= high {
        Ok(Some(Band { low, high }))
    } else {
        Err(shape())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const TWO: &str = "# a comment\n\n[[machine]]\nname = \"here\"\nprofile_ms = 0.5 .. 1\n\
                       created_ms = 5 .. 9\nhello_ms = 5 .. 8.5\nwhy = \"a reason\"\n\n\
                       [[machine]]\nname = \"there\"\nprofile_ms = none\ncreated_ms = none\n\
                       hello_ms = none\n";

    #[test]
    fn a_row_reads_and_a_start_inside_it_holds_and_one_outside_does_not() {
        let rows = parse(TWO).expect("the two rows read");
        assert_eq!(rows.len(), 2);
        let times = StartTimes {
            profile: Duration::from_micros(800),
            created: Duration::from_micros(6_700),
            hello: Duration::from_micros(9_000),
        };
        let verdicts = judge(&rows[0], &times);
        assert!(verdicts[0].holds() && verdicts[1].holds(), "{verdicts:?}");
        assert!(!verdicts[2].holds(), "9 ms is past 8.5");
        assert_eq!(
            verdicts[2].to_string(),
            "hello_ms 9.000 ABOVE its band 5 .. 8.5"
        );
        // A row not yet taken judges nothing, and says so.
        let verdicts = judge(&rows[1], &times);
        assert!(verdicts.iter().all(Verdict::holds));
        assert!(
            verdicts[1]
                .to_string()
                .ends_with("(no band taken on this machine)")
        );
    }

    /// A2697: a figure under its band is a faster machine, so it is printed as that and holds; one
    /// above it is a slower start and fails. Both ends of the band are inside it.
    #[test]
    fn a_figure_below_its_band_is_said_and_holds_and_one_above_it_fails() {
        let rows = parse(TWO).expect("the two rows read");
        let hello = |micros: u64| {
            let times = StartTimes {
                profile: Duration::from_micros(800),
                created: Duration::from_micros(6_700),
                hello: Duration::from_micros(micros),
            };
            let [_, _, verdict] = judge(&rows[0], &times);
            (verdict.holds(), verdict.to_string())
        };
        for (micros, holds, said) in [
            (
                4_995,
                true,
                "hello_ms 4.995 below its band 5 .. 8.5, which holds",
            ),
            (5_000, true, "hello_ms 5.000 in 5 .. 8.5"),
            (8_500, true, "hello_ms 8.500 in 5 .. 8.5"),
            (8_505, false, "hello_ms 8.505 ABOVE its band 5 .. 8.5"),
        ] {
            assert_eq!(hello(micros), (holds, said.to_owned()));
        }
    }

    /// A2223: of two warm starts, one inside the band and one outside it, the median is judged and
    /// holds; two outside fail; and an odd count takes its middle start (ADR 6190).
    #[test]
    fn the_median_of_two_starts_is_judged_and_not_each() {
        let rows = parse(TWO).expect("the two rows read");
        let start = |profile: u64, created: u64, hello: u64| StartTimes {
            profile: Duration::from_micros(profile),
            created: Duration::from_micros(created),
            hello: Duration::from_micros(hello),
        };
        let inside = start(600, 6_000, 6_000);
        let outside = start(1_100, 9_400, 8_800);
        assert!(!judge(&rows[0], &outside).iter().all(Verdict::holds));
        let both = median(&[inside, outside]).expect("two starts have a median");
        assert_eq!(both, start(850, 7_700, 7_400), "the mean of the two");
        assert!(
            judge(&rows[0], &both).iter().all(Verdict::holds),
            "{both:?}"
        );

        let twice = median(&[outside, start(1_200, 9_600, 9_000)]).expect("a median");
        assert!(
            judge(&rows[0], &twice)
                .iter()
                .all(|verdict| !verdict.holds())
        );

        let three = median(&[outside, inside, start(700, 6_500, 9_000)]).expect("a median");
        assert_eq!(
            three,
            start(700, 6_500, 8_800),
            "each figure's middle on its own"
        );
        assert_eq!(median(&[]), None);
    }

    #[test]
    fn a_row_half_written_or_a_key_not_known_is_refused() {
        let missing = "[[machine]]\nname = \"here\"\nprofile_ms = 0.5 .. 1\ncreated_ms = 5 .. 9\n";
        assert!(parse(missing).is_err_and(|error| error.0.contains("hello_ms")));
        let unknown = "[[machine]]\nname = \"here\"\nserved_ms = 1 .. 2\n";
        assert!(parse(unknown).is_err_and(|error| error.0.contains("served_ms")));
        let inverted = "[[machine]]\nname = \"here\"\nprofile_ms = 2 .. 1\n";
        assert!(parse(inverted).is_err());
        assert!(parse("name = \"orphan\"\n").is_err());
    }

    /// The file the gate reads is of its shape, and every row in it reads.
    #[test]
    fn the_workspace_band_file_reads() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let text = std::fs::read_to_string(root.join(BAND_FILE)).expect("the band file is there");
        let rows = parse(&text).expect("every row reads");
        // CI's step judges its starts by the second row's name.
        let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["notebook-i7-3540m", "github-windows-latest"]);
    }
}
