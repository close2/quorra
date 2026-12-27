//! A `DEVMODE`'s device-independent members as plain numbers, and what a job takes from them
//! (ADRs 4541 and 4545).
//!
//! The print dialog answers with a `DEVMODE` (RFC 0017 section 4.3), and a queue states its
//! defaults in one. [`Devmode`] mirrors the members this crate reads or seeds — the numbers
//! `wingdi.h` defines, copied in and out by the `abi` module — so that every decision about them is
//! ordinary Rust, tested on any system: which settings the reader chose ([`Devmode::settings`]),
//! what the dialog is offered ([`Devmode::seed`]), and the resolution fallback regions are drawn at
//! ([`fallback_dpi`]).
//!
//! The whole `DEVMODE`, its driver's private part included, is what the job's ticket is converted
//! from (`PTConvertDevModeToPrintTicket`, ADR 4541), so a choice the reader made on a driver's own
//! page — a tray, a colour mode — reaches the queue even though nothing here names it.

use crate::{Duplex, Orientation, Paper};

/// `dmFields`' bit for `dmOrientation` (`DM_ORIENTATION`).
pub const DM_ORIENTATION: u32 = 0x0000_0001;
/// `dmFields`' bit for `dmPaperSize` (`DM_PAPERSIZE`).
pub const DM_PAPERSIZE: u32 = 0x0000_0002;
/// `dmFields`' bit for `dmCopies` (`DM_COPIES`).
pub const DM_COPIES: u32 = 0x0000_0100;
/// `dmFields`' bit for `dmPrintQuality` (`DM_PRINTQUALITY`).
pub const DM_PRINTQUALITY: u32 = 0x0000_0400;
/// `dmFields`' bit for `dmDuplex` (`DM_DUPLEX`).
pub const DM_DUPLEX: u32 = 0x0000_1000;
/// `dmFields`' bit for `dmYResolution` (`DM_YRESOLUTION`).
pub const DM_YRESOLUTION: u32 = 0x0000_2000;
/// `dmFields`' bit for `dmCollate` (`DM_COLLATE`).
pub const DM_COLLATE: u32 = 0x0000_8000;

/// `dmOrientation`: the paper stands (`DMORIENT_PORTRAIT`).
pub const DMORIENT_PORTRAIT: i16 = 1;
/// `dmOrientation`: the paper lies on its long side (`DMORIENT_LANDSCAPE`).
pub const DMORIENT_LANDSCAPE: i16 = 2;

/// `dmDuplex`: one side (`DMDUP_SIMPLEX`).
pub const DMDUP_SIMPLEX: i16 = 1;
/// `dmDuplex`: two sides, turned on the long edge (`DMDUP_VERTICAL`).
pub const DMDUP_VERTICAL: i16 = 2;
/// `dmDuplex`: two sides, turned on the short edge (`DMDUP_HORIZONTAL`).
pub const DMDUP_HORIZONTAL: i16 = 3;

/// `dmPaperSize`: Letter (`DMPAPER_LETTER`).
pub const DMPAPER_LETTER: i16 = 1;
/// `dmPaperSize`: Tabloid (`DMPAPER_TABLOID`).
pub const DMPAPER_TABLOID: i16 = 3;
/// `dmPaperSize`: Legal (`DMPAPER_LEGAL`).
pub const DMPAPER_LEGAL: i16 = 5;
/// `dmPaperSize`: A3 (`DMPAPER_A3`).
pub const DMPAPER_A3: i16 = 8;
/// `dmPaperSize`: A4 (`DMPAPER_A4`).
pub const DMPAPER_A4: i16 = 9;
/// `dmPaperSize`: A5 (`DMPAPER_A5`).
pub const DMPAPER_A5: i16 = 11;

/// The resolutions a fallback region is drawn at are held inside: RFC 0017 section 4.2's `--dpi`
/// row, "otherwise the printer's, clamped 150–600".
pub const DPI_RANGE: std::ops::RangeInclusive<f32> = 150.0..=600.0;

/// The members of a `DEVMODEW` this crate reads or seeds, as `wingdi.h` numbers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Devmode {
    /// `dmFields`: which of the members below the driver states.
    pub fields: u32,
    /// `dmOrientation`, a `DMORIENT_*` number.
    pub orientation: i16,
    /// `dmPaperSize`, a `DMPAPER_*` number.
    pub paper: i16,
    /// `dmCopies`.
    pub copies: i16,
    /// `dmPrintQuality`: dots per inch where positive, a `DMRES_*` level where negative.
    pub print_quality: i16,
    /// `dmYResolution`, dots per inch.
    pub y_resolution: i16,
    /// `dmDuplex`, a `DMDUP_*` number.
    pub duplex: i16,
    /// `dmCollate`: `DMCOLLATE_TRUE` (1) or `DMCOLLATE_FALSE` (0).
    pub collate: i16,
}

/// A paper a `DEVMODE` states: one of the six this crate names, or another `DMPAPER_*` number,
/// which a report says by its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperSize {
    /// One of `--paper`'s six.
    Named(Paper),
    /// Any other `DMPAPER_*` number, or a driver's own above `DMPAPER_USER`.
    Other(i16),
}

impl std::fmt::Display for PaperSize {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Named(paper) => write!(formatter, "{paper:?}"),
            Self::Other(number) => write!(formatter, "DMPAPER {number}"),
        }
    }
}

/// What a `DEVMODE` states of the settings a job reports, each `None` where `dmFields` is silent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Settings {
    /// `dmCopies`, where at least one.
    pub copies: Option<u32>,
    /// `dmCollate`.
    pub collate: Option<bool>,
    /// `dmDuplex`, where it is one of the three values `wingdi.h` defines.
    pub duplex: Option<Duplex>,
    /// `dmPaperSize`.
    pub paper: Option<PaperSize>,
    /// `dmOrientation`, where it is one of the two values `wingdi.h` defines: how the paper above,
    /// which a `DMPAPER_*` number names in portrait, lies.
    pub orientation: Option<Orientation>,
}

/// What a job offers the dialog to start from: RFC 0017 section 4.3's options, else Table 147.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Seed {
    /// Copies to offer.
    pub copies: Option<u32>,
    /// Collation to offer.
    pub collate: Option<bool>,
    /// The sides to offer.
    pub duplex: Option<Duplex>,
    /// The paper to offer.
    pub paper: Option<Paper>,
}

impl Devmode {
    /// Whether `dmFields` states `bit`.
    fn states(self, bit: u32) -> bool {
        self.fields & bit != 0
    }

    /// The settings this `DEVMODE` states.
    #[must_use]
    pub fn settings(&self) -> Settings {
        Settings {
            copies: self
                .states(DM_COPIES)
                .then(|| u32::try_from(self.copies).ok().filter(|copies| *copies > 0))
                .flatten(),
            collate: self.states(DM_COLLATE).then_some(self.collate != 0),
            duplex: self
                .states(DM_DUPLEX)
                .then_some(match self.duplex {
                    DMDUP_SIMPLEX => Some(Duplex::Simplex),
                    DMDUP_VERTICAL => Some(Duplex::FlipLongEdge),
                    DMDUP_HORIZONTAL => Some(Duplex::FlipShortEdge),
                    _ => None,
                })
                .flatten(),
            paper: self.states(DM_PAPERSIZE).then(|| paper_size(self.paper)),
            orientation: self
                .states(DM_ORIENTATION)
                .then_some(match self.orientation {
                    DMORIENT_PORTRAIT => Some(Orientation::Portrait),
                    DMORIENT_LANDSCAPE => Some(Orientation::Landscape),
                    _ => None,
                })
                .flatten(),
        }
    }

    /// The dialog's starting point: `seed`'s settings written over the queue's own, each with its
    /// `dmFields` bit. A count too large for `dmCopies` is offered as `dmCopies`' largest; the
    /// driver then validates every member (`DocumentProperties` with `DM_IN_BUFFER`). The
    /// orientation is the queue's own, left as it stands: no option and no entry of Table 147
    /// states one, so the dialog opens on the queue's and answers with the person's.
    pub fn seed(&mut self, seed: &Seed) {
        if let Some(copies) = seed.copies {
            self.copies = i16::try_from(copies).unwrap_or(i16::MAX);
            self.fields |= DM_COPIES;
        }
        if let Some(collate) = seed.collate {
            self.collate = i16::from(collate);
            self.fields |= DM_COLLATE;
        }
        if let Some(duplex) = seed.duplex {
            self.duplex = match duplex {
                Duplex::Simplex => DMDUP_SIMPLEX,
                Duplex::FlipLongEdge => DMDUP_VERTICAL,
                Duplex::FlipShortEdge => DMDUP_HORIZONTAL,
            };
            self.fields |= DM_DUPLEX;
        }
        if let Some(paper) = seed.paper {
            self.paper = paper_number(paper);
            self.fields |= DM_PAPERSIZE;
        }
    }

    /// The resolution this `DEVMODE` states in dots per inch, `(x, y)`: `dmPrintQuality` where it
    /// is positive, which `wingdi.h` makes the horizontal resolution, and `dmYResolution` beside it
    /// where stated, else the same. `None` where the quality is a device-independent `DMRES_*`
    /// level, which names no number of dots.
    #[must_use]
    pub fn resolution(&self) -> Option<(u32, u32)> {
        if !self.states(DM_PRINTQUALITY) {
            return None;
        }
        let x = u32::try_from(self.print_quality).ok().filter(|x| *x > 0)?;
        let y = if self.states(DM_YRESOLUTION) {
            u32::try_from(self.y_resolution)
                .ok()
                .filter(|y| *y > 0)
                .unwrap_or(x)
        } else {
            x
        };
        Some((x, y))
    }
}

/// `wingdi.h`'s `DEVMODEW` without a driver's part, in bytes.
const FIXED_BYTES: usize = 220;
/// Where `dmDeviceName` starts and ends (32 UTF-16 code units).
const DEVICE_NAME_AT: usize = 0;
const DEVICE_NAME_END: usize = 64;
/// Where `dmSize` is in it: after `dmDeviceName`'s 32 characters and two version numbers.
const SIZE_AT: usize = 68;
/// Where `dmDriverExtra` is, beside it.
const DRIVER_EXTRA_AT: usize = 70;
/// Where `dmFormName` starts and ends (32 UTF-16 code units).
const FORM_NAME_AT: usize = 102;
const FORM_NAME_END: usize = 166;

/// Why a buffer is not a whole `DEVMODE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotWhole {
    /// It ends inside the fixed structure.
    #[error("the DEVMODE is {0} bytes, shorter than a DEVMODEW's 220")]
    Short(usize),
    /// `dmSize` itself is shorter than a `DEVMODEW`'s fixed 220 bytes.
    #[error("the DEVMODE states dmSize {0}, shorter than a DEVMODEW's 220")]
    Header(usize),
    /// `dmSize` and `dmDriverExtra` together are not the bytes there are.
    #[error("the DEVMODE states {stated} bytes, and {held} were given")]
    Stated {
        /// `dmSize` and `dmDriverExtra`, summed.
        stated: usize,
        /// The buffer's length.
        held: usize,
    },
    /// A fixed UTF-16 name array holds no NUL terminator.
    #[error("the DEVMODE's {0} is not NUL-terminated")]
    Unterminated(&'static str),
}

/// The two fixed UTF-16 name arrays, each with its member's name.
const NAMES: [(std::ops::Range<usize>, &str); 2] = [
    (DEVICE_NAME_AT..DEVICE_NAME_END, "dmDeviceName"),
    (FORM_NAME_AT..FORM_NAME_END, "dmFormName"),
];

/// The one whole `DEVMODE` in the `block` of memory the print dialog answered with: its names ended,
/// what the block holds past the two sizes it states cut away, and the rest [`whole`].
///
/// For the dialog's own answer and nothing a worker sent. A queue on a server often has a name past
/// 31 characters, and a driver that fills the array with it has answered a choice the person made:
/// [`whole`] would refuse the print for the name's 32nd character, which nothing here reads.
///
/// # Errors
///
/// [`NotWhole`], where the block is shorter than what it states or than a `DEVMODEW`.
pub fn from_dialog(mut block: Vec<u8>) -> Result<Vec<u8>, NotWhole> {
    end_names(&mut block);
    if let (Some(size), Some(extra)) = (word(&block, SIZE_AT), word(&block, DRIVER_EXTRA_AT)) {
        block.truncate(size.saturating_add(extra));
    }
    whole(&block)?;
    Ok(block)
}

/// The two bytes at `at` as a number, where there are two.
fn word(bytes: &[u8], at: usize) -> Option<usize> {
    bytes
        .get(at..)
        .and_then(<[u8]>::first_chunk::<2>)
        .map(|pair| usize::from(u16::from_le_bytes(*pair)))
}

/// Ends in place a name that fills its whole array, by its last character; every other byte stays.
fn end_names(bytes: &mut [u8]) {
    for (range, _) in NAMES {
        let Some(name) = bytes.get_mut(range) else {
            continue;
        };
        let (units, _) = name.as_chunks_mut::<2>();
        if !units.contains(&[0, 0])
            && let Some(last) = units.last_mut()
        {
            *last = [0, 0];
        }
    }
}

/// Whether `bytes` are one whole `DEVMODEW`: the fixed structure with `dmSize >= 220`,
/// NUL-terminated `dmDeviceName` and `dmFormName` arrays, and `dmSize + dmDriverExtra` summing to
/// exactly the length given.
///
/// `CreateDCW` and `ResetDCW` take a `DEVMODE` by its address alone, and `wingdi.h`'s page promises
/// a driver "a DEVMODEW buffer that is no smaller than (dmSize + dmDriverExtra) bytes"
/// (<https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-devmodew>). So the two
/// stated sizes are what a driver reads by, and a buffer another process sent keeps that promise
/// only where this holds (ADR 9672).
///
/// # Errors
///
/// [`NotWhole`], saying which check failed.
pub fn whole(bytes: &[u8]) -> Result<(), NotWhole> {
    let (Some(size), Some(extra)) = (word(bytes, SIZE_AT), word(bytes, DRIVER_EXTRA_AT)) else {
        return Err(NotWhole::Short(bytes.len()));
    };
    if bytes.len() < FIXED_BYTES {
        return Err(NotWhole::Short(bytes.len()));
    }
    if size < FIXED_BYTES {
        return Err(NotWhole::Header(size));
    }
    let stated = size.saturating_add(extra);
    if stated != bytes.len() {
        return Err(NotWhole::Stated {
            stated,
            held: bytes.len(),
        });
    }
    for (range, field) in NAMES {
        let terminated = bytes
            .get(range)
            .is_some_and(|slice| slice.as_chunks::<2>().0.contains(&[0, 0]));
        if !terminated {
            return Err(NotWhole::Unterminated(field));
        }
    }
    Ok(())
}

/// `dmPaperSize`'s number as a [`PaperSize`].
#[must_use]
pub fn paper_size(number: i16) -> PaperSize {
    match number {
        DMPAPER_LETTER => PaperSize::Named(Paper::Letter),
        DMPAPER_TABLOID => PaperSize::Named(Paper::Tabloid),
        DMPAPER_LEGAL => PaperSize::Named(Paper::Legal),
        DMPAPER_A3 => PaperSize::Named(Paper::A3),
        DMPAPER_A4 => PaperSize::Named(Paper::A4),
        DMPAPER_A5 => PaperSize::Named(Paper::A5),
        other => PaperSize::Other(other),
    }
}

/// A named paper's `DMPAPER_*` number.
#[must_use]
pub fn paper_number(paper: Paper) -> i16 {
    match paper {
        Paper::Letter => DMPAPER_LETTER,
        Paper::Tabloid => DMPAPER_TABLOID,
        Paper::Legal => DMPAPER_LEGAL,
        Paper::A3 => DMPAPER_A3,
        Paper::A4 => DMPAPER_A4,
        Paper::A5 => DMPAPER_A5,
    }
}

/// The resolution a fallback region is drawn at when the reader gave no `--dpi` (ADR 4545): the
/// one the `DEVMODE` states, else the finest `DeviceCapabilities`' `DC_ENUMRESOLUTIONS` lists, the
/// larger of its two axes so that neither is drawn coarser than the device prints it, held inside
/// [`DPI_RANGE`]; `None` where the printer states neither.
#[must_use]
pub fn fallback_dpi(stated: Option<(u32, u32)>, listed: &[(i32, i32)]) -> Option<f32> {
    let finest = stated.map(|(x, y)| x.max(y)).or_else(|| {
        listed
            .iter()
            .filter_map(|&(x, y)| u32::try_from(x.max(y)).ok())
            .filter(|dpi| *dpi > 0)
            .max()
    })?;
    // Every resolution a driver states is far below 2^24, so the conversion is exact; a larger
    // number is clamped to the range's top either way.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a printer's dots per inch is far below 2^24, where f32 holds every integer"
    )]
    let dpi = finest as f32;
    Some(dpi.clamp(*DPI_RANGE.start(), *DPI_RANGE.end()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dialogs_devmode_states_only_what_its_fields_name() {
        let answered = Devmode {
            fields: DM_COPIES | DM_COLLATE | DM_DUPLEX | DM_PAPERSIZE | DM_ORIENTATION,
            orientation: DMORIENT_LANDSCAPE,
            paper: DMPAPER_A4,
            copies: 3,
            collate: 1,
            duplex: DMDUP_HORIZONTAL,
            ..Devmode::default()
        };
        assert_eq!(
            answered.settings(),
            Settings {
                copies: Some(3),
                collate: Some(true),
                duplex: Some(Duplex::FlipShortEdge),
                paper: Some(PaperSize::Named(Paper::A4)),
                orientation: Some(Orientation::Landscape),
            }
        );
        let silent = Devmode {
            fields: 0,
            ..answered
        };
        assert_eq!(silent.settings(), Settings::default());
        let other = Devmode {
            fields: DM_PAPERSIZE | DM_DUPLEX | DM_COPIES | DM_ORIENTATION,
            orientation: 3,
            paper: 13,
            duplex: 7,
            copies: 0,
            ..Devmode::default()
        };
        assert_eq!(
            other.settings(),
            Settings {
                paper: Some(PaperSize::Other(13)),
                ..Settings::default()
            }
        );
    }

    #[test]
    fn a_seed_is_what_the_dialog_reads_back() {
        let mut queue = Devmode {
            fields: DM_PAPERSIZE | DM_ORIENTATION,
            orientation: DMORIENT_LANDSCAPE,
            paper: DMPAPER_LETTER,
            ..Devmode::default()
        };
        queue.seed(&Seed {
            copies: Some(2),
            collate: Some(false),
            duplex: Some(Duplex::FlipLongEdge),
            paper: Some(Paper::A3),
        });
        assert_eq!(
            queue.settings(),
            Settings {
                copies: Some(2),
                collate: Some(false),
                duplex: Some(Duplex::FlipLongEdge),
                paper: Some(PaperSize::Named(Paper::A3)),
                orientation: Some(Orientation::Landscape),
            }
        );
        let mut untouched = Devmode::default();
        untouched.seed(&Seed::default());
        assert_eq!(untouched, Devmode::default());
        let mut many = Devmode::default();
        many.seed(&Seed {
            copies: Some(100_000),
            ..Seed::default()
        });
        assert_eq!(many.copies, i16::MAX);
    }

    /// A buffer is a `DEVMODE` where its two stated sizes are its length: 220 bytes of
    /// `wingdi.h`'s structure, then the driver's part.
    #[test]
    fn a_devmode_is_whole_where_its_stated_sizes_are_its_length() {
        let stating = |length: usize, size: u16, extra: u16| {
            let mut bytes = vec![0_u8; length];
            bytes[SIZE_AT..DRIVER_EXTRA_AT].copy_from_slice(&size.to_le_bytes());
            bytes[DRIVER_EXTRA_AT..72].copy_from_slice(&extra.to_le_bytes());
            bytes
        };
        assert_eq!(whole(&stating(220, 220, 0)), Ok(()));
        assert_eq!(whole(&stating(1244, 220, 1024)), Ok(()));
        for (length, extra) in [(220, 65_535), (1244, 1023), (1244, 1025)] {
            assert_eq!(
                whole(&stating(length, 220, extra)),
                Err(NotWhole::Stated {
                    stated: 220 + usize::from(extra),
                    held: length,
                })
            );
        }
        assert_eq!(whole(&stating(156, 156, 0)), Err(NotWhole::Short(156)));
        assert_eq!(whole(&[]), Err(NotWhole::Short(0)));
        assert_eq!(whole(&stating(220, 156, 64)), Err(NotWhole::Header(156)));

        let mut bad_device = stating(220, 220, 0);
        bad_device[DEVICE_NAME_AT..DEVICE_NAME_END].fill(b'A');
        assert_eq!(
            whole(&bad_device),
            Err(NotWhole::Unterminated("dmDeviceName"))
        );

        let mut bad_form = stating(220, 220, 0);
        bad_form[FORM_NAME_AT..FORM_NAME_END].fill(b'F');
        assert_eq!(whole(&bad_form), Err(NotWhole::Unterminated("dmFormName")));
    }

    /// The dialog's answer with a name of 32 characters is ended by its last one and is then whole,
    /// with every other byte as the driver wrote it; an ended one is not touched.
    #[test]
    fn a_name_that_fills_its_array_is_ended_and_nothing_else_moves() {
        let mut filled = vec![7_u8; 300];
        filled[SIZE_AT..DRIVER_EXTRA_AT].copy_from_slice(&220_u16.to_le_bytes());
        filled[DRIVER_EXTRA_AT..72].copy_from_slice(&80_u16.to_le_bytes());
        assert!(whole(&filled).is_err());
        let mut ended = filled.clone();
        end_names(&mut ended);
        assert_eq!(whole(&ended), Ok(()));
        let moved: Vec<usize> = (0..filled.len())
            .filter(|&at| filled[at] != ended[at])
            .collect();
        assert_eq!(moved, [62, 63, 164, 165]);
        let again = ended.clone();
        end_names(&mut ended);
        assert_eq!(ended, again);
        // Too short to hold them: `whole` says so, and nothing is written.
        end_names(&mut [1_u8; 10]);
    }

    /// The dialog's block as Windows gives it: memory rounded up past the `DEVMODE` in it, whose
    /// driver filled `dmDeviceName` with the name of a queue on a server. What is kept is the 300
    /// bytes it states, whole; a block that states more than it holds is refused.
    #[test]
    fn a_dialogs_block_with_a_full_name_is_kept_as_the_one_devmode_it_states() {
        let mut block = vec![0_u8; 512];
        block[DEVICE_NAME_AT..DEVICE_NAME_END].fill(b'A');
        block[SIZE_AT..DRIVER_EXTRA_AT].copy_from_slice(&220_u16.to_le_bytes());
        block[DRIVER_EXTRA_AT..72].copy_from_slice(&80_u16.to_le_bytes());
        block[299] = 9;
        block[300] = 7;
        let kept = from_dialog(block.clone()).expect("the person's choice is kept");
        assert_eq!(kept.len(), 300);
        assert_eq!(kept[299], 9);
        assert_eq!(whole(&kept), Ok(()));
        assert_eq!(kept[..62], block[..62]);
        assert_eq!(kept[62..64], [0, 0]);

        block.truncate(299);
        assert_eq!(
            from_dialog(block),
            Err(NotWhole::Stated {
                stated: 300,
                held: 299,
            })
        );
        assert_eq!(from_dialog(Vec::new()), Err(NotWhole::Short(0)));
    }

    #[test]
    fn every_named_paper_goes_out_and_comes_back_as_itself() {
        for paper in [
            Paper::A3,
            Paper::A4,
            Paper::A5,
            Paper::Letter,
            Paper::Legal,
            Paper::Tabloid,
        ] {
            assert_eq!(paper_size(paper_number(paper)), PaperSize::Named(paper));
        }
    }

    #[test]
    fn the_printers_resolution_is_its_stated_dots_else_its_finest_listed_inside_the_range() {
        let stated = Devmode {
            fields: DM_PRINTQUALITY | DM_YRESOLUTION,
            print_quality: 300,
            y_resolution: 600,
            ..Devmode::default()
        };
        assert_eq!(stated.resolution(), Some((300, 600)));
        assert_eq!(fallback_dpi(stated.resolution(), &[]), Some(600.0));
        let draft = Devmode {
            fields: DM_PRINTQUALITY,
            print_quality: -1,
            ..Devmode::default()
        };
        assert_eq!(draft.resolution(), None);
        assert_eq!(
            fallback_dpi(draft.resolution(), &[(300, 300), (600, 1200)]),
            Some(600.0)
        );
        assert_eq!(fallback_dpi(Some((72, 72)), &[]), Some(150.0));
        assert_eq!(fallback_dpi(None, &[(400, 400)]), Some(400.0));
        assert_eq!(fallback_dpi(None, &[]), None);
        let x_only = Devmode {
            fields: DM_PRINTQUALITY,
            print_quality: 360,
            ..Devmode::default()
        };
        assert_eq!(x_only.resolution(), Some((360, 360)));
    }

    /// The numbers above are `wingdi.h`'s; on Windows they are checked against Microsoft's own
    /// bindings, which `cargo check --all-targets` for a Windows target compiles.
    #[cfg(windows)]
    #[test]
    fn the_numbers_are_wingdis() {
        use windows::Win32::Graphics::Gdi as gdi;
        assert_eq!(DM_ORIENTATION, gdi::DM_ORIENTATION.0);
        assert_eq!(
            DMORIENT_PORTRAIT,
            i16::try_from(gdi::DMORIENT_PORTRAIT).unwrap_or(0)
        );
        assert_eq!(
            DMORIENT_LANDSCAPE,
            i16::try_from(gdi::DMORIENT_LANDSCAPE).unwrap_or(0)
        );
        assert_eq!(FIXED_BYTES, size_of::<gdi::DEVMODEW>());
        assert_eq!(SIZE_AT, std::mem::offset_of!(gdi::DEVMODEW, dmSize));
        assert_eq!(
            DRIVER_EXTRA_AT,
            std::mem::offset_of!(gdi::DEVMODEW, dmDriverExtra)
        );
        assert_eq!(DM_PAPERSIZE, gdi::DM_PAPERSIZE.0);
        assert_eq!(DM_COPIES, gdi::DM_COPIES.0);
        assert_eq!(DM_PRINTQUALITY, gdi::DM_PRINTQUALITY.0);
        assert_eq!(DM_DUPLEX, gdi::DM_DUPLEX.0);
        assert_eq!(DM_YRESOLUTION, gdi::DM_YRESOLUTION.0);
        assert_eq!(DM_COLLATE, gdi::DM_COLLATE.0);
        assert_eq!(DMDUP_SIMPLEX, gdi::DMDUP_SIMPLEX.0);
        assert_eq!(DMDUP_VERTICAL, gdi::DMDUP_VERTICAL.0);
        assert_eq!(DMDUP_HORIZONTAL, gdi::DMDUP_HORIZONTAL.0);
        assert_eq!(
            DMPAPER_LETTER,
            i16::try_from(gdi::DMPAPER_LETTER).unwrap_or(0)
        );
        assert_eq!(
            DMPAPER_TABLOID,
            i16::try_from(gdi::DMPAPER_TABLOID).unwrap_or(0)
        );
        assert_eq!(
            DMPAPER_LEGAL,
            i16::try_from(gdi::DMPAPER_LEGAL).unwrap_or(0)
        );
        assert_eq!(DMPAPER_A3, i16::try_from(gdi::DMPAPER_A3).unwrap_or(0));
        assert_eq!(DMPAPER_A4, i16::try_from(gdi::DMPAPER_A4).unwrap_or(0));
        assert_eq!(DMPAPER_A5, i16::try_from(gdi::DMPAPER_A5).unwrap_or(0));
    }
}
