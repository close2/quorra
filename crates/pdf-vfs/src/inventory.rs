//! What this document has, answered once and remembered per generation: the page names, the
//! embedded files, the metadata stream and the images of a page.
//!
//! The free functions the directory, the read and the write modules share. The inventories that
//! need the worker are remembered on [`crate::Current`] or in the cache, so that a name's
//! validation does not ask the same question again (trap 33).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use pdf_transform::pattern::{COMPONENT_BYTES, fitted, split_extension};

use crate::cache::Cache;
use crate::error::VfsError;
use crate::layout::{Generator, Kind, Route};
use crate::path;
use crate::worker::{Answer, Query};
use crate::{Current, DirEntry, Embedded, mismatch};

/// The row a path names, checked against what this document actually has.
///
/// [`path::resolve`] answers structurally; this is where a page number past the end, an
/// unoffered resolution and an attachment the document does not file become
/// [`VfsError::NoSuchPath`]. Two answers rather than one on purpose: a face passes arbitrary
/// paths, and "not in the layout" and "not in this document" are the same error to it and
/// different errors to a reader of this code.
pub(crate) fn locate_in(
    current: &Current,
    path: &str,
    resolutions: &[u32],
    cache: &Cache,
) -> Result<(&'static Route, path::Captures), VfsError> {
    let missing = || VfsError::NoSuchPath(path.to_owned());
    let (route, captures) = path::resolve(path).ok_or_else(missing)?;
    if let Some(page) = captures.page
        && (page > current.pages || page == 0)
    {
        return Err(missing());
    }
    if let Some(dpi) = captures.dpi
        && !resolutions.contains(&dpi)
    {
        return Err(missing());
    }
    match route.generator {
        // `path::resolve` reads any zero-padded spelling at least the minimum width; this is
        // where the *document's* width decides, so a 12 000-page document's first page is
        // `00001.pdf` and nothing answers to `0001.pdf`.
        Generator::ExtractedPage | Generator::RenderedPage | Generator::PageText => {
            let page = captures.page.ok_or_else(missing)?;
            if !spells(current, path, page) {
                return Err(missing());
            }
        }
        Generator::ImageInventory | Generator::ImagePageOrdinals => {
            if let Some(page) = captures.page
                && !spells(current, path, page)
            {
                return Err(missing());
            }
        }
        Generator::ExtractedImage => {
            let page = captures.page.ok_or_else(missing)?;
            let name = captures.name.clone().ok_or_else(missing)?;
            // The inventory rather than the extraction. Validating a name by re-running the run
            // that produced it is what made a wide directory quadratic (ADR 0886): on
            // a page of ten thousand images every `stat` and every `open` paid 176 ms here while
            // the bytes it was about sat in the cache.
            if !spells(current, path, page) || !image_names(cache, current, page)?.contains(&name) {
                return Err(missing());
            }
        }
        Generator::ExtractedAttachment => {
            let name = captures.name.clone().ok_or_else(missing)?;
            if !attachments(current)?
                .iter()
                .any(|embedded| embedded.file_name == name)
            {
                return Err(missing());
            }
        }
        _ => {}
    }
    // §14.3.2's stream is the one file in this tree whose *existence* the document states, so it
    // is the one row whose validation cannot derive its answer. It asks [`metadata_stream`]
    // rather than the worker, which is what keeps it one question a generation. Outside the match
    // rather than an arm of it, because a `?` cannot live in a match guard and an arm that only
    // asks a question reads as though it were doing something else.
    if route.generator == Generator::MetadataStream && metadata_stream(cache, current)?.is_none() {
        return Err(missing());
    }
    Ok((route, captures))
}

/// Whether the path spells its page ordinal at this document's own width.
///
/// [`path::resolve`] has read the ordinal from any spelling at least the *minimum* width, so
/// what is left is the document's own: a twelve-thousand-page document's first page is
/// `00001.pdf` and nothing answers to `0001.pdf`. It is asked of every component rather than of the one the
/// route puts the ordinal in, which is loose in principle and exact for this table — the only
/// component that can equal a page's stem is the one the ordinal came from, and every row whose
/// path holds a second variable component (an image's name, an attachment's) checks that
/// component against the document's own inventory in the same breath.
pub(crate) fn spells(current: &Current, path: &str, page: usize) -> bool {
    let width = width(current);
    let expected = path::page_name_stem(page, width);
    path::components(path).is_some_and(|parts| {
        parts.iter().any(|part| {
            part == &expected.as_str()
                || part
                    .split_once('.')
                    .is_some_and(|(stem, _)| stem == expected.as_str())
        })
    })
}

/// How many digits a page ordinal takes in this document.
///
/// RFC 0003 section 4's "zero-padded ordinal; width from page count", with four as the floor
/// so that a five-page document reads like the RFC's own example.
pub(crate) fn width(current: &Current) -> usize {
    current.pages.to_string().len().max(path::MIN_ORDINAL_WIDTH)
}

/// One name per page, at the document's width, with this extension.
pub(crate) fn page_names(current: &Current, extension: &str) -> Vec<DirEntry> {
    let width = width(current);
    (1..=current.pages)
        .map(|page| DirEntry {
            name: path::page_name(page, width, extension),
            kind: Kind::File,
        })
        .collect()
}

/// §7.11.4's embedded files, read once per generation, under the names the tree lists.
///
/// ISO 32000-2 §7.11.4.1:
///
/// > This makes the PDF file a self-contained unit that can be stored or transmitted as a
/// > single entity.
///
/// Which is why the mount can show them at all, and why the names are the document's rather
/// than this program's: the file specification says what the file is called. What this does
/// to them is the minimum a directory requires — `pdf_transform::pattern::sanitise`'s
/// replacement of the bytes a file name may not hold, then `.` and `..` and the empty name,
/// then a deterministic suffix where two of the document's names collide after that. What
/// a read or a removal is asked by is the file's place in the worker's inventory, never a name:
/// a document may give two files one name, and the listed name is unique where that is not
/// (review 2395's F01).
pub(crate) fn attachments(current: &Current) -> Result<Arc<Vec<Embedded>>, VfsError> {
    let mut held = current
        .attachments
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(known) = held.as_ref() {
        return Ok(Arc::clone(known));
    }
    let Answer::Attachments(entries) = current.ask(&Query::AttachmentInventory)? else {
        return Err(VfsError::Worker(mismatch(&Answer::Absent, "attachments")));
    };
    // **Who keeps the plain name is decided by the files themselves, not by where the
    // inventory happens to list them** (review 2395's F12). The inventory's order is the
    // tree's, and §7.9.6 sorts a name tree's keys, so a foreign update adding `a/b` lists it
    // before `a_b`; given suffixes in that order, the name `a_b` would pass from the file the
    // document spells so to the newcomer, and a script reading or deleting by the name it read
    // before would reach the other file. So a name the document spells exactly is claimed
    // before one made by replacing characters a directory cannot hold; then by the document's
    // own name, so that two replaced spellings are ordered by what they replaced; and only last
    // by the inventory's place, which is where two files the document names identically
    // differ at all (ADR 4135).
    let entries: Vec<(usize, String, String)> = entries
        .into_iter()
        .enumerate()
        .map(|(index, entry)| (index, safe_name(&entry.name), entry.name))
        .collect();
    let mut claiming: Vec<&(usize, String, String)> = entries.iter().collect();
    claiming.sort_by(
        |(left, left_safe, left_name), (right, right_safe, right_name)| {
            (left_safe != left_name, left_name, left).cmp(&(
                right_safe != right_name,
                right_name,
                right,
            ))
        },
    );
    // A set, and a next suffix per name: the uniqueness is a lookup rather than a scan, so a
    // document that names four thousand annotations' files `x` costs four thousand lookups
    // and not the cube of it (review 2395's F11).
    //
    // **Every plain name is claimed before any suffix is given** (review 2472's T06, ADR 4135's
    // promise kept): a suffix given while the claims were still being walked could take a later
    // file's own spelling — `a`, `a` and `a~2` would list the second `a` as `a~2` and the
    // document's `a~2` as `a~2~2`, and a foreign update removing the second `a` would move the
    // name `a~2` back to the other file. So the first pass claims each plain name for the first
    // file in the order above, and the second gives the rest their suffixes around every name
    // already claimed.
    let mut taken: HashSet<String> = HashSet::with_capacity(entries.len());
    let mut embedded = Vec::with_capacity(entries.len());
    let mut unclaimed = Vec::new();
    for entry in claiming {
        let (index, safe, _) = entry;
        if taken.insert(safe.clone()) {
            embedded.push(Embedded {
                file_name: safe.clone(),
                ordinal: index.saturating_add(1),
            });
        } else {
            unclaimed.push(entry);
        }
    }
    let mut next_suffix: HashMap<String, u32> = HashMap::new();
    for (index, safe, _) in unclaimed {
        let (stem, extension) = split_extension(safe);
        let numbered = |number: u32| {
            let ending = format!("{extension}{COLLISION_MARK}{number}");
            fitted(stem, &ending)
        };
        // By the name as the longest number leaves it: long names that differ in what makes room for
        // the number alone come to one name, and one count serves them.
        let suffix = next_suffix.entry(numbered(u32::MAX)).or_insert(1);
        let file_name = loop {
            *suffix = suffix.saturating_add(1);
            let candidate = numbered(*suffix);
            if !taken.contains(&candidate) {
                break candidate;
            }
        };
        taken.insert(file_name.clone());
        embedded.push(Embedded {
            file_name,
            ordinal: index.saturating_add(1),
        });
    }
    // The listing keeps the document's order; only the claiming above was reordered.
    embedded.sort_by_key(|file| file.ordinal);
    let shared = Arc::new(embedded);
    *held = Some(Arc::clone(&shared));
    Ok(shared)
}

/// What separates a document's name from the number a later file of the same name is given:
/// `photo.jpg`, then `photo.jpg~2`. RFC 0003 section 4 states it, so a person reading a listing
/// can tell the generated part from the document's.
pub(crate) const COLLISION_MARK: char = '~';

/// §14.3.2's document-level metadata stream, asked of the worker once a generation.
///
/// **`meta/xmp.xml` is the one file in this tree whose existence the *document* states**, so it is
/// the one row whose path validation cannot derive its answer and has to ask a question. That
/// question is not the whole stream, put again on every listing of `/meta` and on every `stat`
/// and `open` under it — trap 33's shape exactly, and invisible to `Vfs::generated` because the
/// bytes are produced once. [`crate::Vfs::questions`] is what counts it (ADR 0894).
///
/// So: the bytes go into the cache under the path they belong to, which means a validation warms
/// the read the way a listing of `images/NNNN/` does; a document that states no stream is
/// remembered as stating none, which costs one bool a generation; and the only way this asks the
/// worker twice is the cache forgetting the bytes in between, which [`crate::Vfs::forgotten`] counts.
pub(crate) fn metadata_stream(
    cache: &Cache,
    current: &Current,
) -> Result<Option<Arc<[u8]>>, VfsError> {
    // The layout's own row, which has no variable component: `crate::layout`'s table spells it
    // once and this is the only other place it is written. `tests/a_face.rs` holds the pair
    // together by asking for the file and requiring that nothing was asked twice — a constant
    // that did not match the row would cache under a path no reader looks at, and the repeat
    // would say so.
    const XMP: &str = "/meta/xmp.xml";
    if let Some(bytes) = cache.get(current.generation, XMP) {
        return Ok(Some(bytes));
    }
    let mut known = current
        .metadata
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if *known == Some(false) {
        return Ok(None);
    }
    match current.ask(&Query::MetadataStream)? {
        Answer::Bytes(bytes) => {
            *known = Some(true);
            Ok(Some(cache.put(current.generation, XMP, bytes)))
        }
        Answer::Absent => {
            *known = Some(false);
            Ok(None)
        }
        other => Err(VfsError::Worker(mismatch(&other, "bytes"))),
    }
}

/// The directory one page's images are listed in.
fn images_directory(current: &Current, page: usize) -> String {
    format!("/images/{}", path::page_name_stem(page, width(current)))
}

/// What `images/NNNN/` holds, without producing it a second time.
///
/// **The listing of that directory *is* the extraction's own output names** — the whole argument
/// for `crate::layout`'s departure from RFC 0003 section 4, because a listing and a read that are
/// one call cannot disagree — so every question about a path under it used to run the extraction:
/// [`locate_in`]'s validation, [`crate::Vfs::entries_of`]'s listing, and the [`crate::Vfs::stat`] and
/// [`crate::Vfs::open`] that go through the first of those. On a page of ten thousand images that is one
/// extraction per question rather than per run (ADR 0886).
///
/// So the *names* are kept where the content is kept, past the eviction of the content, exactly as
/// a length is: `Cache::inventory`. They are a run's own output names rather than a guess, which is
/// the same rule RFC 0003 section 5.5 states for a size.
pub(crate) fn image_names(
    cache: &Cache,
    current: &Current,
    page: usize,
) -> Result<Arc<[String]>, VfsError> {
    if let Some(names) = cache.inventory(current.generation, &images_directory(current, page)) {
        return Ok(names);
    }
    let mut names: Vec<String> = Vec::new();
    for name in extract_images(cache, current, page)?.keys() {
        names.push(name.clone());
    }
    Ok(names.into())
}

/// One extraction, every output kept, and the names noted.
///
/// A page's images come out of one `pdf_transform::images` run, so reading them one at a time
/// would re-run it once per file — and a `cp -r` of an `images/NNNN/` directory reads them all.
/// The whole run goes into the cache under each output's own path; the cache's byte budget decides
/// how much of it survives, which is the one place a decision about memory belongs. The
/// inventory is noted beside it and is not under that budget, because a name is not content.
/// A run of more images than a directory may list is refused before any of it is kept: how many a
/// page has is the worker's word (ADR 10414).
pub(crate) fn extract_images(
    cache: &Cache,
    current: &Current,
    page: usize,
) -> Result<std::collections::BTreeMap<String, Arc<[u8]>>, VfsError> {
    let directory = images_directory(current, page);
    let run = images(current, page)?;
    if run.len() > current.max_entries {
        return Err(VfsError::TooManyEntries {
            path: directory,
            count: run.len(),
            ceiling: current.max_entries,
        });
    }
    let mut kept = std::collections::BTreeMap::new();
    for (output, bytes) in run {
        let at = format!("{directory}/{output}");
        let shared = cache.put(current.generation, &at, bytes);
        kept.insert(output, shared);
    }
    let names: Arc<[String]> = kept.keys().cloned().collect::<Vec<String>>().into();
    cache.note_inventory(current.generation, &directory, names);
    Ok(kept)
}

/// One page's images, by the name each output took: the run itself, asked of the worker.
fn images(
    current: &Current,
    page: usize,
) -> Result<std::collections::BTreeMap<String, Vec<u8>>, VfsError> {
    match current.ask(&Query::ExtractImages { page })? {
        Answer::Files(files) => {
            if let Some(name) = files.keys().find(|name| !an_image_name(name)) {
                return Err(VfsError::Worker(crate::worker::WorkerError::Refused(
                    format!(
                        "the worker named an image of page {} {:?}, which is not a name this \
                     directory may hold, and its answer was refused",
                        page.saturating_add(1),
                        confined_transport::untrusted::said(
                            name,
                            confined_transport::untrusted::SENTENCE_BYTES
                        )
                    ),
                )));
            }
            Ok(files)
        }
        other => Err(VfsError::Worker(mismatch(&other, "files"))),
    }
}

/// The longest name a directory's entry has on the file systems a mount is read from: POSIX's
/// `NAME_MAX` as Linux states it, 255 bytes.
const LONGEST_NAME: usize = COMPONENT_BYTES;

/// Whether a name the worker gave an extracted image is one this directory may list and the cache
/// may key: the name [`safe_name`] would make of it, unchanged, not hidden, no longer than a file
/// system's own [`LONGEST_NAME`], and with nothing a terminal would obey (review 2385's W04, ADR
/// 4042).
///
/// The names are `pdf_transform::images`'s own, from its pattern and the page's numbers, so an
/// honest worker's pass; attachments' names are a document's and are made safe instead, but an
/// image name that needed making safe is a worker that did not run that code, and its answer is
/// not used.
fn an_image_name(name: &str) -> bool {
    safe_name(name) == name
        && !name.starts_with('.')
        && name.len() <= LONGEST_NAME
        && !name.chars().any(confined_transport::untrusted::escaped)
}

/// A name a directory can hold, from a name a document wrote.
///
/// Four steps, and the order is the point: `pdf_transform::pattern::sanitise` first, because it
/// is the tree's one statement of which bytes a file name may not hold, with the bidirectional
/// controls `confined_transport::untrusted::escaped` names beside it; then the two names that
/// are not names, `.` and `..`, and the empty one, each replaced rather than rejected — a
/// document may file an attachment under any string, and refusing to show it would be a silent
/// loss; and last the length, the stem cut so that the name with its extension is one a file system
/// takes ([`LONGEST_NAME`]), since a listing with a longer one is a file nobody can open.
pub(crate) fn safe_name(name: &str) -> String {
    // `sanitise` replaces controls and separators; a bidirectional control is a format
    // character rather than a control, and it reorders what a listing shows around it — a
    // `txt.exe` that reads as `exe.txt` — so it is replaced as well (review 2395's F05).
    let clean: String = pdf_transform::pattern::sanitise(name)
        .chars()
        .map(|character| {
            if confined_transport::untrusted::escaped(character) {
                '_'
            } else {
                character
            }
        })
        .collect();
    match clean.as_str() {
        "" | "." => String::from("_"),
        ".." => String::from("__"),
        _ => {
            let (stem, extension) = split_extension(&clean);
            fitted(stem, extension)
        }
    }
}

/// The last component of a layout pattern, which is the name it takes in its parent's listing.
pub(crate) fn last_component(pattern: &str) -> String {
    pattern.rsplit('/').next().unwrap_or(pattern).to_owned()
}
