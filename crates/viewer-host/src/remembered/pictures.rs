//! The small picture of a remembered document's first page, for the window without a document (ADR 11536).
//!
//! One file each in a directory beside the list, named by the sum of the document's path and readable by
//! its owner alone. **A picture is there only while its document is in the list**: it is put there under
//! the list's lock and only for a document that stands in it, and whatever takes a document out of the list
//! takes its picture first.
//!
//! It is drawn from the document while that is open in the window, a second after its first page was up, on
//! a thread of its own, as the file has it and without what a person typed. The page shown waits for none of it.

use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use pdf_model::progress::Speculation;
use pdf_render::{Interrupt, Size, TargetSpec, Transform};
use sha2::Digest as _;
use viewer_core::{ReadPlace, StepPlaceReader};

use super::store::{self, List};
use crate::left_unsaved::{put as put_whole, slot};
use crate::step_pictures::{Small, drawn};

/// The room for a picture beside its document's name, in logical pixels: a page of A4 is 51 of them wide.
pub const WIDE: u32 = 54;

/// How high that is.
pub const HIGH: u32 = 72;

/// How many pixels there are to a logical one, on every screen: a letter of a page's text is three high.
const FINE: u32 = 2;

/// How a file begins, by which it is known.
const HEAD: &[u8; 8] = b"quorra-p";

/// How long the page itself has the machine first.
const FIRST: Duration = Duration::from_secs(1);

/// A page that takes longer than this has no picture.
const LONGEST: Duration = Duration::from_secs(10);

/// Where the pictures lie for the list at `list`.
fn directory(list: &Path) -> PathBuf {
    list.with_extension("pictures")
}

/// Where the picture of the document at `path` lies.
fn place(list: &Path, path: &Path) -> PathBuf {
    use std::fmt::Write as _;
    let sum = sha2::Sha256::digest(path.as_os_str().as_encoded_bytes());
    let mut name = String::new();
    for byte in sum.iter().take(16) {
        // A `String` takes every write.
        let _ = write!(name, "{byte:02x}");
    }
    directory(list).join(name)
}

/// The most bytes one file holds: how it begins, its two sides, and three for each pixel.
const MOST: u64 = 8 + 4 + (WIDE * FINE * HIGH * FINE * 3) as u64;

/// The file that holds `small`: its two sides, and red, green and blue of each pixel from the top left.
fn written(small: &Small) -> Option<Vec<u8>> {
    let mut bytes = HEAD.to_vec();
    for side in [small.width, small.height] {
        bytes.extend(u16::try_from(side).ok()?.to_le_bytes());
    }
    for [red, green, blue, _] in small.rgba.as_chunks::<4>().0 {
        bytes.extend([red, green, blue]);
    }
    Some(bytes)
}

/// The picture `bytes` hold, or nothing for a file that is none.
fn of(bytes: &[u8]) -> Option<Small> {
    let (sides, pixels) = bytes.strip_prefix(HEAD)?.split_at_checked(4)?;
    let [a, b, c, d] = *sides.as_array::<4>()?;
    let (width, height) = (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
    let (width, height) = (u32::from(width), u32::from(height));
    let fits = (1..=WIDE * FINE).contains(&width) && (1..=HIGH * FINE).contains(&height);
    let (pixels, over) = pixels.as_chunks::<3>();
    if !fits || !over.is_empty() || u32::try_from(pixels.len()) != Ok(width.checked_mul(height)?) {
        return None;
    }
    let rgba = pixels
        .iter()
        .flat_map(|[red, green, blue]| [*red, *green, *blue, 0xFF])
        .collect();
    Some(Small {
        width,
        height,
        rgba: Arc::new(rgba),
    })
}

/// The picture of the document at `path` in the list at `list`, where there is one. One that cannot be read
/// is none: it is drawn anew when the document is opened.
pub(super) fn read(list: &Path, path: &Path) -> Option<Small> {
    let at = place(list, path);
    // Asked of the name before the file is opened: opening a pipe would wait for its other end.
    if !at.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    let file = std::fs::File::open(at).ok()?;
    file.take(MOST.saturating_add(1))
        .read_to_end(&mut bytes)
        .ok()?;
    of(&bytes)
}

/// Puts `small` there for the document at `path`, unless that is not in the list any more or `stop` says
/// that no picture is wanted.
fn keep(list: &Path, path: &Path, small: &Small, stop: &Speculation) -> io::Result<()> {
    let Some(bytes) = written(small) else {
        return Ok(());
    };
    if list.symlink_metadata().is_err() {
        return Ok(());
    }
    let _held = store::hold(list)?;
    let (listed, _) = store::read(list);
    if stop.is_cancelled() || !listed.0.iter().any(|entry| entry.path == path) {
        return Ok(());
    }
    slot::make(&directory(list))?;
    put_whole(&place(list, path), &bytes)
}

/// Takes away every picture that is of no document in `listed`. The caller holds the lock.
pub(super) fn keep_only(list: &Path, listed: &List) -> io::Result<()> {
    let found = match std::fs::read_dir(directory(list)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        found => found?,
    };
    let wanted: Vec<PathBuf> = listed
        .0
        .iter()
        .map(|entry| place(list, &entry.path))
        .collect();
    for one in found {
        let one = one?.path();
        if !wanted.contains(&one) {
            gone(&one)?;
        }
    }
    Ok(())
}

/// Takes the picture of the document at `path` away.
pub(super) fn forget(list: &Path, path: &Path) -> io::Result<()> {
    gone(&place(list, path))
}

/// Takes all of them away, and their directory. The caller holds the lock.
pub(super) fn forget_all(list: &Path) -> io::Result<()> {
    keep_only(list, &List::default())?;
    match std::fs::remove_dir(directory(list)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Whether there are any.
pub(super) fn any(list: &Path) -> bool {
    directory(list).symlink_metadata().is_ok()
}

fn gone(file: &Path) -> io::Result<()> {
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The thread that draws them, one after the other. Dropped, it draws and keeps no more.
#[derive(Debug)]
pub(super) struct Painter {
    asked: Sender<Asked>,
    /// What stops each drawing it was asked for.
    stops: Vec<(Speculation, Interrupt)>,
}

#[derive(Debug)]
struct Asked {
    path: PathBuf,
    page: StepPlaceReader,
    interrupt: Interrupt,
}

impl Drop for Painter {
    fn drop(&mut self) {
        for (stop, interrupt) in &self.stops {
            stop.cancel();
            interrupt.raise();
        }
    }
}

impl Painter {
    pub(super) fn start(list: PathBuf) -> io::Result<Self> {
        let (asked, takes) = channel();
        std::thread::Builder::new()
            .name("quorra-pictures".to_owned())
            .spawn(move || paints(&list, &takes))?;
        Ok(Self {
            asked,
            stops: Vec::new(),
        })
    }

    /// Has the picture of the document at `path` drawn from its first `page`.
    pub(super) fn draw(&mut self, path: PathBuf, page: StepPlaceReader) {
        let interrupt = Interrupt::new();
        self.stops.push((page.stop(), interrupt.clone()));
        // It ends only where its sender does.
        let _ = self.asked.send(Asked {
            path,
            page,
            interrupt,
        });
    }
}

fn paints(list: &Path, takes: &Receiver<Asked>) {
    while let Ok(Asked {
        path,
        page,
        interrupt,
    }) = takes.recv()
    {
        std::thread::sleep(FIRST);
        let stop = page.stop();
        if stop.is_cancelled() {
            continue;
        }
        let raised = interrupt.clone();
        let (sends, comes) = channel();
        let picture = std::thread::scope(|scope| {
            scope.spawn(move || {
                // Whoever waits for it is told of a page that was too slow already.
                let _ = sends.send(drawn(&page, raised, whole));
            });
            comes.recv_timeout(LONGEST).unwrap_or_else(|_| {
                stop.cancel();
                interrupt.raise();
                None
            })
        });
        let kept = match picture {
            Some(small) => keep(list, &path, &small, &stop),
            // One of an earlier sitting would be of a page the document may not have any more.
            None => forget(list, &path),
        };
        if let Err(error) = kept {
            crate::say!(
                "note: the small picture of {} was not kept: {error}",
                path.display()
            );
        }
    }
}

/// The whole page, as large as the room is.
fn whole(place: &ReadPlace) -> Option<TargetSpec> {
    let Size { width, height } = place.list.page_size;
    if !(width > 0.0 && height > 0.0 && width.is_finite() && height.is_finite()) {
        return None;
    }
    #[expect(clippy::cast_precision_loss, reason = "a hundred and a half")]
    let (wide, high) = ((WIDE * FINE) as f32, (HIGH * FINE) as f32);
    let zoom = (wide / width).min(high / height);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "between one and a hundred and a half"
    )]
    let side = |length: f32, most: f32| (length * zoom).round().clamp(1.0, most) as u32;
    let (across, down) = (side(width, wide), side(height, high));
    #[expect(clippy::cast_precision_loss, reason = "a hundred and a half")]
    let (right, bottom) = (across as f32, down as f32);
    // A display list has its origin at the bottom left and a raster at the top left.
    Some(TargetSpec {
        width: across,
        height: down,
        transform: Transform::new(right / width, 0.0, 0.0, -bottom / height, 0.0, bottom),
    })
}
