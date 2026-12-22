//! The confined worker's messages on its two pipes (ADR 5080): each a frame of a JSON header and a
//! byte payload, and the codec of every value the print system's calls carry.
//!
//! ```text
//!   frame := header-length (u32, little-endian) · header (UTF-8 JSON object)
//!            · payload-length (u64, little-endian) · payload
//! ```
//!
//! The header carries the names, numbers and sentences; the payload the one large thing a message
//! has — the document, a package, a band stream, a PNG sample — so none of it is ever escaped into
//! JSON. **Both sides read what the other wrote as untrusted**: the broker reads a worker that has
//! read a hostile document, so every length is held to a limit before anything is allocated for it,
//! and a value of the wrong shape is a [`WireError`], never a default.

use std::io::{Read, Write};

use print_job::capabilities::{BinFeature, InputBin};
use serde_json::{Value, json};

use print_job::ticket::{Duplex, Paper};

use crate::devmode::{Devmode, Seed};
use crate::dialog::{Answer, Choice, MAX_RANGES, Request};
use crate::wait::Ended;
use crate::{
    DevicePaper, Error, Orientation, PackageTarget, QueueDefaults, SheetPaper, SheetSize, Spooled,
    Transport,
};

/// The largest header either side reads: a report's lines and a queue's bins are well inside it.
const HEADER_LIMIT: u32 = 16 << 20;

/// A message that does not read.
#[derive(Debug, thiserror::Error)]
pub enum WireError {
    /// The pipe failed or ended inside a frame.
    #[error("the pipe failed: {0}")]
    Pipe(#[from] std::io::Error),
    /// A length past what the reader takes.
    #[error("a {what} of {length} bytes is past the {limit} this side reads")]
    TooLong {
        /// The header or the payload.
        what: &'static str,
        /// The length the frame stated.
        length: u64,
        /// The reader's limit.
        limit: u64,
    },
    /// The header is not a JSON object, or a value in it is not of the shape stated.
    #[error("the message does not read: {0}")]
    Shape(String),
}

/// One message: its header and its payload, which is empty where the message has none.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// The JSON object.
    pub header: Value,
    /// The bytes.
    pub payload: Vec<u8>,
}

/// Writes one frame and flushes it.
///
/// # Errors
///
/// The pipe's.
pub fn write(output: &mut impl Write, header: &Value, payload: &[u8]) -> std::io::Result<()> {
    let text = header.to_string();
    let length = u32::try_from(text.len())
        .map_err(|_| std::io::Error::other("a header past 4 GiB is not written"))?;
    output.write_all(&length.to_le_bytes())?;
    output.write_all(text.as_bytes())?;
    output.write_all(&(payload.len() as u64).to_le_bytes())?;
    output.write_all(payload)?;
    output.flush()
}

/// Reads one frame whose payload is at most `payload_limit` bytes; `None` where the pipe ended
/// cleanly before a frame began.
///
/// # Errors
///
/// [`WireError`] for a pipe that failed or ended inside the frame, a length past its limit, or a
/// header that is not a JSON object.
pub fn read(input: &mut impl Read, payload_limit: u64) -> Result<Option<Frame>, WireError> {
    let mut length = [0_u8; 4];
    let mut got = 0;
    while got < length.len() {
        match input.read(&mut length[got..])? {
            0 if got == 0 => return Ok(None),
            0 => return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into()),
            read => got = got.saturating_add(read),
        }
    }
    let length = u32::from_le_bytes(length);
    if length > HEADER_LIMIT {
        return Err(WireError::TooLong {
            what: "header",
            length: u64::from(length),
            limit: u64::from(HEADER_LIMIT),
        });
    }
    let header = exactly(input, u64::from(length))?;
    let header: Value =
        serde_json::from_slice(&header).map_err(|error| WireError::Shape(error.to_string()))?;
    if !header.is_object() {
        return Err(WireError::Shape("the header is not an object".to_owned()));
    }
    let mut length = [0_u8; 8];
    input.read_exact(&mut length)?;
    let length = u64::from_le_bytes(length);
    if length > payload_limit {
        return Err(WireError::TooLong {
            what: "payload",
            length,
            limit: payload_limit,
        });
    }
    let payload = exactly(input, length)?;
    Ok(Some(Frame { header, payload }))
}

/// `length` bytes, read into a buffer that grows with what arrives rather than one allocated for
/// what the frame claims.
fn exactly(input: &mut impl Read, length: u64) -> Result<Vec<u8>, WireError> {
    let mut bytes = Vec::new();
    let read = input.take(length).read_to_end(&mut bytes)?;
    if read as u64 != length {
        return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into());
    }
    Ok(bytes)
}

/// A shape error naming what was expected.
pub(crate) fn shape(what: &str) -> WireError {
    WireError::Shape(format!("{what} is missing or not of its shape"))
}

/// `header[key]` as a string.
pub(crate) fn text<'a>(header: &'a Value, key: &str) -> Result<&'a str, WireError> {
    header[key].as_str().ok_or_else(|| shape(key))
}

/// `header[key]` as a string or null.
pub(crate) fn text_or_null(header: &Value, key: &str) -> Result<Option<String>, WireError> {
    match &header[key] {
        Value::Null => Ok(None),
        Value::String(text) => Ok(Some(text.clone())),
        _ => Err(shape(key)),
    }
}

/// `value` as a list of strings.
pub(crate) fn texts(value: &Value, what: &str) -> Result<Vec<String>, WireError> {
    value
        .as_array()
        .ok_or_else(|| shape(what))?
        .iter()
        .map(|item| item.as_str().map(str::to_owned).ok_or_else(|| shape(what)))
        .collect()
}

/// `value` as a whole number in `T`'s range.
pub(crate) fn number<T: TryFrom<i64>>(value: &Value, what: &str) -> Result<T, WireError> {
    value
        .as_i64()
        .and_then(|number| T::try_from(number).ok())
        .ok_or_else(|| shape(what))
}

/// A failure as the worker is told it: the variants a job's report words differently by name, the
/// rest as the sentence the broker's error said.
pub(crate) fn error_to(error: &Error) -> Value {
    match error {
        Error::NotWindows => json!({ "kind": "not_windows" }),
        Error::PrinterNotFound(name) => json!({ "kind": "printer_not_found", "name": name }),
        Error::NoDefaultPrinter => json!({ "kind": "no_default_printer" }),
        other => json!({ "kind": "said", "text": other.to_string() }),
    }
}

/// [`error_to`]'s reading.
pub(crate) fn error_from(value: &Value) -> Result<Error, WireError> {
    match text(value, "kind")? {
        "not_windows" => Ok(Error::NotWindows),
        "printer_not_found" => Ok(Error::PrinterNotFound(text(value, "name")?.to_owned())),
        "no_default_printer" => Ok(Error::NoDefaultPrinter),
        "said" => Ok(Error::Brokered(text(value, "text")?.to_owned())),
        _ => Err(shape("an error's kind")),
    }
}

/// A queue's defaults.
pub(crate) fn queue_to(queue: &QueueDefaults) -> Value {
    json!({
        "devmode": devmode_to(queue.devmode),
        "resolutions": resolutions_to(&queue.resolutions),
        "xps_driver": queue.xps_driver,
    })
}

/// [`queue_to`]'s reading.
pub(crate) fn queue_from(value: &Value) -> Result<QueueDefaults, WireError> {
    let devmode = devmode_from(&value["devmode"])?;
    let resolutions = resolutions_from(&value["resolutions"])?;
    let xps_driver = match &value["xps_driver"] {
        Value::Null => None,
        Value::Bool(xps) => Some(*xps),
        _ => return Err(shape("xps_driver")),
    };
    Ok(QueueDefaults {
        devmode,
        resolutions,
        xps_driver,
    })
}

/// A `DEVMODE`'s members this crate reads, as eight numbers.
fn devmode_to(devmode: Devmode) -> Value {
    json!([
        devmode.fields,
        devmode.paper,
        devmode.copies,
        devmode.print_quality,
        devmode.y_resolution,
        devmode.duplex,
        devmode.collate,
        devmode.orientation
    ])
}

/// [`devmode_to`]'s reading.
fn devmode_from(value: &Value) -> Result<Devmode, WireError> {
    let fields = value
        .as_array()
        .filter(|fields| fields.len() == 8)
        .ok_or_else(|| shape("the DEVMODE's eight members"))?;
    let member = |at: usize| number::<i16>(&fields[at], "a DEVMODE member");
    Ok(Devmode {
        fields: number(&fields[0], "dmFields")?,
        paper: member(1)?,
        copies: member(2)?,
        print_quality: member(3)?,
        y_resolution: member(4)?,
        duplex: member(5)?,
        collate: member(6)?,
        orientation: member(7)?,
    })
}

/// A queue's resolutions, each a pair.
fn resolutions_to(resolutions: &[(i32, i32)]) -> Value {
    resolutions.iter().map(|&(x, y)| json!([x, y])).collect()
}

/// [`resolutions_to`]'s reading.
fn resolutions_from(value: &Value) -> Result<Vec<(i32, i32)>, WireError> {
    value
        .as_array()
        .ok_or_else(|| shape("the resolutions"))?
        .iter()
        .map(|pair| match pair.as_array().map(Vec::as_slice) {
            Some([x, y]) => Ok((number(x, "a resolution")?, number(y, "a resolution")?)),
            _ => Err(shape("a resolution")),
        })
        .collect()
}

/// Page ranges, each a pair of page numbers.
fn ranges_to(ranges: &[(u32, u32)]) -> Value {
    ranges
        .iter()
        .map(|&(first, last)| json!([first, last]))
        .collect()
}

/// [`ranges_to`]'s reading: at most [`MAX_RANGES`], each from page 1 and none backwards, and none
/// past `pages` where it is given.
fn ranges_from(value: &Value, pages: Option<u32>) -> Result<Vec<(u32, u32)>, WireError> {
    let ranges = value
        .as_array()
        .filter(|ranges| ranges.len() <= MAX_RANGES)
        .ok_or_else(|| shape("the page ranges, at most MAX_RANGES"))?;
    ranges
        .iter()
        .map(|pair| match pair.as_array().map(Vec::as_slice) {
            Some([first, last]) => {
                let (first, last) = (number(first, "a page")?, number(last, "a page")?);
                let inside = pages.is_none_or(|pages| last <= pages);
                if 1 <= first && first <= last && inside {
                    Ok((first, last))
                } else {
                    Err(shape("a page range inside the document"))
                }
            }
            _ => Err(shape("a page range")),
        })
        .collect()
}

/// The print dialog's request, put by the worker: the document it read decides the pages and the
/// ranges, and the broker opens the dialog on them (ADR 5238).
pub(crate) fn request_to(request: &Request) -> Value {
    let seed = request.seed;
    json!({
        "printer": request.printer,
        "seed": {
            "copies": seed.copies,
            "collate": seed.collate,
            "duplex": seed.duplex.map(|duplex| match duplex {
                Duplex::Simplex => "simplex",
                Duplex::FlipShortEdge => "short",
                Duplex::FlipLongEdge => "long",
            }),
            "paper": seed.paper.map(Paper::keyword),
        },
        "tray_ticket": request.tray_ticket,
        "pages": request.pages,
        "ranges": ranges_to(&request.ranges),
    })
}

/// [`request_to`]'s reading, by the broker. The worker is not trusted with the dialog's bounds:
/// a request with no page, more ranges than the dialog's buffer holds, or a range outside the
/// document does not read.
pub(crate) fn request_from(value: &Value) -> Result<Request, WireError> {
    let pages: u32 = number(&value["pages"], "the pages")?;
    if pages == 0 {
        return Err(shape("a document of at least one page"));
    }
    let seed = &value["seed"];
    let copies = match &seed["copies"] {
        Value::Null => None,
        copies => Some(number(copies, "the copies")?),
    };
    let collate = match &seed["collate"] {
        Value::Null => None,
        Value::Bool(collate) => Some(*collate),
        _ => return Err(shape("the collation")),
    };
    let duplex = match &seed["duplex"] {
        Value::Null => None,
        duplex => Some(match duplex.as_str() {
            Some("simplex") => Duplex::Simplex,
            Some("short") => Duplex::FlipShortEdge,
            Some("long") => Duplex::FlipLongEdge,
            _ => return Err(shape("the sides")),
        }),
    };
    let paper = match &seed["paper"] {
        Value::Null => None,
        paper => Some(
            Paper::ALL
                .into_iter()
                .find(|known| paper.as_str() == Some(known.keyword()))
                .ok_or_else(|| shape("the paper"))?,
        ),
    };
    Ok(Request {
        printer: text(value, "printer")?.to_owned(),
        seed: Seed {
            copies,
            collate,
            duplex,
            paper,
        },
        tray_ticket: text_or_null(value, "tray_ticket")?,
        pages,
        ranges: ranges_from(&value["ranges"], Some(pages))?,
    })
}

/// The dialog's answer, as the broker returns it: cancelled, or the printer, the `DEVMODE`'s bytes
/// and members, the ranges and the queue's resolutions.
pub(crate) fn answer_to(answer: &Answer) -> Value {
    match answer {
        Answer::Cancelled => json!({ "cancelled": true }),
        Answer::Print(choice) => json!({
            "printer": choice.printer,
            "devmode": choice.devmode,
            "fields": devmode_to(choice.fields),
            "ranges": choice.ranges.as_deref().map(ranges_to),
            "resolutions": resolutions_to(&choice.resolutions),
        }),
    }
}

/// [`answer_to`]'s reading, by the worker.
pub(crate) fn answer_from(value: &Value) -> Result<Answer, WireError> {
    if value.get("cancelled") == Some(&Value::Bool(true)) {
        return Ok(Answer::Cancelled);
    }
    Ok(Answer::Print(Choice {
        printer: text(value, "printer")?.to_owned(),
        devmode: value["devmode"]
            .as_array()
            .ok_or_else(|| shape("the DEVMODE"))?
            .iter()
            .map(|byte| number(byte, "a DEVMODE byte"))
            .collect::<Result<_, _>>()?,
        fields: devmode_from(&value["fields"])?,
        ranges: match &value["ranges"] {
            Value::Null => None,
            ranges => Some(ranges_from(ranges, None)?),
        },
        resolutions: resolutions_from(&value["resolutions"])?,
    }))
}

/// A queue's input bins.
pub(crate) fn bins_to(bins: &[InputBin]) -> Value {
    bins.iter()
        .map(|bin| {
            json!({
                "feature": match bin.feature {
                    BinFeature::Job => "job",
                    BinFeature::Document => "document",
                    BinFeature::Page => "page",
                },
                "namespace": bin.namespace,
                "name": bin.name,
                "written": bin.written,
                "display_name": bin.display_name,
            })
        })
        .collect()
}

/// [`bins_to`]'s reading.
pub(crate) fn bins_from(value: &Value) -> Result<Vec<InputBin>, WireError> {
    value
        .as_array()
        .ok_or_else(|| shape("the bins"))?
        .iter()
        .map(|bin| {
            Ok(InputBin {
                feature: match text(bin, "feature")? {
                    "job" => BinFeature::Job,
                    "document" => BinFeature::Document,
                    "page" => BinFeature::Page,
                    _ => return Err(shape("a bin's feature")),
                },
                namespace: text(bin, "namespace")?.to_owned(),
                name: text(bin, "name")?.to_owned(),
                written: text(bin, "written")?.to_owned(),
                display_name: text_or_null(bin, "display_name")?,
            })
        })
        .collect()
}

/// A sheet's paper, for a band job.
pub(crate) fn paper_to(paper: Option<SheetPaper>) -> Value {
    let Some(SheetPaper { size, orientation }) = paper else {
        return Value::Null;
    };
    let landscape = orientation == Orientation::Landscape;
    match size {
        SheetSize::Number(number) => json!({ "number": number, "landscape": landscape }),
        SheetSize::Tenths { width, length } => {
            json!({ "tenths": [width, length], "landscape": landscape })
        }
    }
}

/// [`paper_to`]'s reading.
pub(crate) fn paper_from(value: &Value) -> Result<Option<SheetPaper>, WireError> {
    if value.is_null() {
        return Ok(None);
    }
    let orientation = match value.get("landscape").and_then(Value::as_bool) {
        Some(true) => Orientation::Landscape,
        Some(false) => Orientation::Portrait,
        None => return Err(shape("how a sheet's paper lies")),
    };
    let size = if let Some(stated) = value.get("number") {
        SheetSize::Number(number(stated, "a paper's number")?)
    } else {
        match value
            .get("tenths")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
        {
            Some([width, length]) => SheetSize::Tenths {
                width: number(width, "a paper's width")?,
                length: number(length, "a paper's length")?,
            },
            _ => return Err(shape("a sheet's paper")),
        }
    };
    Ok(Some(SheetPaper { size, orientation }))
}

/// Each sheet's paper, for a call that asks what the device answers them with.
pub(crate) fn papers_from(value: &Value) -> Result<Vec<Option<SheetPaper>>, WireError> {
    value
        .as_array()
        .ok_or_else(|| shape("the papers"))?
        .iter()
        .map(paper_from)
        .collect()
}

/// The papers a device answered with, each its resolution and its physical page.
pub(crate) fn device_papers_to(papers: &[DevicePaper]) -> Value {
    papers
        .iter()
        .map(|paper| json!([paper.dpi.0, paper.dpi.1, paper.physical.0, paper.physical.1]))
        .collect()
}

/// [`device_papers_to`]'s reading.
pub(crate) fn device_papers_from(value: &Value) -> Result<Vec<DevicePaper>, WireError> {
    let units = |value| number(value, "a device's paper");
    value
        .as_array()
        .ok_or_else(|| shape("the device's papers"))?
        .iter()
        .map(|paper| match paper.as_array().map(Vec::as_slice) {
            Some([x, y, width, height]) => Ok(DevicePaper {
                dpi: (units(x)?, units(y)?),
                physical: (units(width)?, units(height)?),
            }),
            _ => Err(shape("a device's paper")),
        })
        .collect()
}

/// What a spool answered.
pub(crate) fn spooled_to(spooled: &Spooled) -> Value {
    json!({
        "pages": spooled.pages,
        "target": match spooled.target {
            Transport::Package(PackageTarget::OpenXps) => json!("openxps"),
            Transport::Package(PackageTarget::MsXps) => json!("msxps"),
            Transport::GdiBands { png } => json!({ "gdi_bands": png }),
        },
        "job": spooled.job,
        "waited": match &spooled.waited {
            None => Value::Null,
            Some(Ended::Printed(how)) => json!({ "printed": how }),
            Some(Ended::Failed(how)) => json!({ "failed": how }),
            Some(Ended::StillQueued(how)) => json!({ "still_queued": how }),
        },
    })
}

/// [`spooled_to`]'s reading.
pub(crate) fn spooled_from(value: &Value) -> Result<Spooled, WireError> {
    let target = match &value["target"] {
        Value::String(word) if word == "openxps" => Transport::Package(PackageTarget::OpenXps),
        Value::String(word) if word == "msxps" => Transport::Package(PackageTarget::MsXps),
        other => match other.get("gdi_bands").and_then(Value::as_bool) {
            Some(png) => Transport::GdiBands { png },
            None => return Err(shape("the spool's target")),
        },
    };
    let job = match &value["job"] {
        Value::Null => None,
        job => Some(number(job, "the job's number")?),
    };
    let waited = match &value["waited"] {
        Value::Null => None,
        waited => {
            let said = |key: &str| waited.get(key).and_then(Value::as_str).map(str::to_owned);
            if let Some(how) = said("printed") {
                Some(Ended::Printed(how))
            } else if let Some(how) = said("failed") {
                Some(Ended::Failed(how))
            } else if let Some(how) = said("still_queued") {
                Some(Ended::StillQueued(how))
            } else {
                return Err(shape("how the job ended"));
            }
        }
    };
    Ok(Spooled {
        pages: number(&value["pages"], "the pages spooled")?,
        target,
        job,
        waited,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_reads_back_as_written_and_a_clean_end_is_none() {
        let mut pipe = Vec::new();
        write(&mut pipe, &json!({ "call": "printers" }), b"").unwrap();
        write(
            &mut pipe,
            &json!({ "call": "takes_png", "printer": "P" }),
            b"\x89PNG",
        )
        .unwrap();
        let mut input = pipe.as_slice();
        let first = read(&mut input, 16).unwrap().unwrap();
        assert_eq!(first.header, json!({ "call": "printers" }));
        assert_eq!(first.payload, Vec::<u8>::new());
        let second = read(&mut input, 16).unwrap().unwrap();
        assert_eq!(second.payload, b"\x89PNG");
        assert!(read(&mut input, 16).unwrap().is_none());
    }

    #[test]
    fn a_payload_past_the_limit_is_refused_before_it_is_read() {
        let mut pipe = Vec::new();
        write(&mut pipe, &json!({}), &[0; 32]).unwrap();
        let refused = read(&mut pipe.as_slice(), 31).unwrap_err();
        assert!(matches!(
            refused,
            WireError::TooLong {
                what: "payload",
                length: 32,
                limit: 31
            }
        ));
    }

    #[test]
    fn a_frame_cut_short_or_a_header_not_an_object_is_an_error() {
        let mut pipe = Vec::new();
        write(&mut pipe, &json!({ "a": 1 }), b"abc").unwrap();
        pipe.truncate(pipe.len().saturating_sub(1));
        assert!(matches!(
            read(&mut pipe.as_slice(), 16),
            Err(WireError::Pipe(_))
        ));
        let mut list = Vec::new();
        write(&mut list, &json!([1]), b"").unwrap();
        assert!(matches!(
            read(&mut list.as_slice(), 16),
            Err(WireError::Shape(_))
        ));
    }

    /// ADR 5238: the broker opens the dialog on what the worker asked, and a worker is not trusted
    /// with the dialog's bounds — no pages, a range outside the document or backwards, more ranges
    /// than the dialog's buffer, or a byte past 255 in an answer does not read.
    #[test]
    fn a_dialog_request_outside_the_document_does_not_read() {
        let request = |pages: Value, ranges: Value| {
            request_from(&json!({
                "printer": "P", "seed": {}, "tray_ticket": null, "pages": pages, "ranges": ranges,
            }))
        };
        assert!(request(json!(3), json!([[1, 3]])).is_ok());
        for (pages, ranges) in [
            (json!(0), json!([])),
            (json!(3), json!([[1, 4]])),
            (json!(3), json!([[0, 1]])),
            (json!(3), json!([[3, 2]])),
            (json!(3), json!([[1]])),
            (json!(-1), json!([])),
            (json!(3), json!(vec![[1, 1]; MAX_RANGES + 1])),
        ] {
            assert!(
                matches!(
                    request(pages.clone(), ranges.clone()),
                    Err(WireError::Shape(_))
                ),
                "{pages} {ranges}"
            );
        }
        let unknown_paper = json!({
            "printer": "P", "seed": { "paper": "psk:ISOB5" }, "tray_ticket": null, "pages": 1,
            "ranges": [],
        });
        assert!(request_from(&unknown_paper).is_err());
        let wide_byte = json!({
            "printer": "P", "devmode": [256], "fields": [0, 0, 0, 0, 0, 0, 0, 0], "ranges": null,
            "resolutions": [],
        });
        assert!(answer_from(&wide_byte).is_err());
    }

    #[test]
    fn a_sheets_paper_and_a_devices_read_back_as_written() {
        for paper in [
            None,
            Some(SheetPaper {
                size: SheetSize::Number(9),
                orientation: Orientation::Landscape,
            }),
            Some(SheetPaper {
                size: SheetSize::Tenths {
                    width: 2100,
                    length: 2970,
                },
                orientation: Orientation::Portrait,
            }),
        ] {
            assert_eq!(paper_from(&paper_to(paper)).unwrap(), paper);
        }
        let devices = vec![DevicePaper {
            dpi: (600, 300),
            physical: (5100, 3300),
        }];
        assert_eq!(
            device_papers_from(&device_papers_to(&devices)).unwrap(),
            devices
        );
    }

    #[test]
    fn every_value_a_call_carries_reads_back_as_written() {
        let queue = QueueDefaults {
            devmode: Devmode {
                fields: 0x0001_0203,
                orientation: 2,
                paper: 9,
                copies: 2,
                print_quality: -4,
                y_resolution: 600,
                duplex: 2,
                collate: 1,
            },
            resolutions: vec![(300, 300), (600, 600)],
            xps_driver: Some(false),
        };
        assert_eq!(queue_from(&queue_to(&queue)).unwrap(), queue);
        let bins = vec![InputBin {
            feature: BinFeature::Page,
            namespace: "urn:driver".to_owned(),
            name: "Tray2".to_owned(),
            written: "ns0000:Tray2".to_owned(),
            display_name: Some("Tray 2".to_owned()),
        }];
        assert_eq!(bins_from(&bins_to(&bins)).unwrap(), bins);
        let request = Request {
            printer: "Office".to_owned(),
            seed: Seed {
                copies: Some(2),
                collate: Some(true),
                duplex: Some(Duplex::FlipLongEdge),
                paper: Some(Paper::Letter),
            },
            tray_ticket: Some("<psf:PrintTicket/>".to_owned()),
            pages: 9,
            ranges: vec![(1, 3), (7, 9)],
        };
        assert_eq!(request_from(&request_to(&request)).unwrap(), request);
        let bare = Request {
            seed: Seed::default(),
            tray_ticket: None,
            ranges: Vec::new(),
            ..request
        };
        assert_eq!(request_from(&request_to(&bare)).unwrap(), bare);
        let choice = Answer::Print(Choice {
            printer: "Office".to_owned(),
            devmode: vec![0, 1, 254, 255],
            fields: queue.devmode,
            ranges: Some(vec![(2, 4)]),
            resolutions: vec![(600, 600)],
        });
        assert_eq!(answer_from(&answer_to(&choice)).unwrap(), choice);
        let every_page = Answer::Print(Choice {
            printer: "Office".to_owned(),
            devmode: Vec::new(),
            fields: Devmode::default(),
            ranges: None,
            resolutions: Vec::new(),
        });
        assert_eq!(answer_from(&answer_to(&every_page)).unwrap(), every_page);
        assert_eq!(
            answer_from(&answer_to(&Answer::Cancelled)).unwrap(),
            Answer::Cancelled
        );
        let spooled = Spooled {
            pages: 3,
            target: Transport::GdiBands { png: true },
            job: Some(17),
            waited: Some(Ended::StillQueued("paused".to_owned())),
        };
        assert_eq!(spooled_from(&spooled_to(&spooled)).unwrap(), spooled);
        for error in [
            Error::NotWindows,
            Error::PrinterNotFound("Q".to_owned()),
            Error::NoDefaultPrinter,
        ] {
            assert_eq!(error_from(&error_to(&error)).unwrap(), error);
        }
        let call = Error::Call {
            call: "OpenPrinterW",
            code: 5,
            message: "Access is denied.".to_owned(),
        };
        assert_eq!(
            error_from(&error_to(&call)).unwrap().to_string(),
            call.to_string()
        );
    }
}
