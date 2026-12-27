//! The package's `PrintTicket`, from ISO 32000-2 Table 147's print entries.
//!
//! ECMA-388 section 9.1.9 leaves the format of a `PrintTicket` part implementation-defined, and
//! a job-wide ticket is attached to the `FixedDocumentSequence` part (section 9.1.9.1). The format
//! written is Microsoft's Print Schema, the one the Print Document Package API reads
//! (<https://learn.microsoft.com/en-us/windows/win32/printdocs/printschema>), with two of its
//! keywords for Table 147's entries, `JobCopiesAllDocuments` and
//! `JobDuplexAllDocumentsContiguously`, and a third, `PageMediaSize`, for the paper a reader names
//! (RFC 0017 section 4.2's `--paper`), which no entry of Table 147 states; `--collate` is
//! `JobCollateAllDocuments` and `--tray` `JobInputBin` (ADR 4870). Table 147's other print entries
//! are not a printer's setting: `/PrintScaling` decides the placement the job makes
//! ([`crate::sheet`]), `/PickTrayByPDFSize` the paper each sheet asks for in its own page ticket
//! ([`SheetMedia`]) under `JobInputBin`'s `AutoSelect`, and `/PrintPageRange` which pages the job
//! holds (ADR 4339 point 2, where they are a silent job's defaults).
//!
//! A paper is named by its portrait size and turned by a second keyword, `PageOrientation`
//! ([`Orientation`], ADR 9669), so whatever states a paper here states how it lies as well.

use std::fmt::Write as _;

use crate::capabilities::{FRAMEWORK, InputBin};

/// Table 147's `/Duplex`: "The paper handling option that shall be used when printing the PDF file
/// from the print dialogue."
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Duplex {
    /// `Simplex`: "Print single-sided".
    Simplex,
    /// `DuplexFlipShortEdge`: "Duplex and flip on the short edge of the sheet".
    FlipShortEdge,
    /// `DuplexFlipLongEdge`: "Duplex and flip on the long edge of the sheet".
    FlipLongEdge,
}

/// How a sheet of paper lies, `psk:PageOrientation`: the Print Schema "\[d]escribes the orientation
/// of the physical media sheet" by it
/// (<https://learn.microsoft.com/en-us/windows/win32/printdocs/pageorientation>).
///
/// The schema's two reversed orientations are the same sheet fed the other way round, which no
/// `DEVMODE` states and no placement here depends on, so they are not named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Orientation {
    /// The paper stands on its short side.
    #[default]
    Portrait,
    /// The paper lies on its long side.
    Landscape,
}

impl Orientation {
    /// How a sheet `width` by `height` lies: landscape where it is wider than it is tall.
    #[must_use]
    pub fn of_sheet(width: f32, height: f32) -> Self {
        if width > height {
            Self::Landscape
        } else {
            Self::Portrait
        }
    }

    /// A paper's portrait size as a sheet lying this way, width and height.
    #[must_use]
    pub fn laid<T>(self, (width, height): (T, T)) -> (T, T) {
        match self {
            Self::Portrait => (width, height),
            Self::Landscape => (height, width),
        }
    }

    /// Its word in a report.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Portrait => "portrait",
            Self::Landscape => "landscape",
        }
    }

    /// The feature stating it.
    fn feature(self) -> &'static str {
        match self {
            Self::Portrait => {
                "<psf:Feature name=\"psk:PageOrientation\"><psf:Option name=\"psk:Portrait\"/>\
                 </psf:Feature>"
            }
            Self::Landscape => {
                "<psf:Feature name=\"psk:PageOrientation\"><psf:Option name=\"psk:Landscape\"/>\
                 </psf:Feature>"
            }
        }
    }
}

/// The settings a job carries to the printer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ticket {
    /// Table 147's `/NumCopies`, or the reader's own count; `None` leaves the printer's default.
    pub copies: Option<u32>,
    /// Table 147's `/Duplex`; `None` leaves the printer's default.
    pub duplex: Option<Duplex>,
    /// The paper the reader named; `None` leaves the printer's default. No entry of Table 147
    /// states a paper, so only a reader's option sets it.
    pub paper: Option<Paper>,
    /// How the job's one paper lies, where its sheets were laid out on one (ADR 9669); `None`
    /// leaves the printer's default. The pages are already placed on a sheet lying this way, so a
    /// queue whose default is the other must be told.
    pub orientation: Option<Orientation>,
    /// Whether the copies are collated, `psk:JobCollateAllDocuments`; `None` leaves the printer's
    /// default. No entry of Table 147 states a collation, so only a reader's option sets it.
    pub collate: Option<bool>,
    /// The input bin, `psk:JobInputBin`; `None` leaves the printer's default (ADR 4870).
    pub tray: Option<Tray>,
}

/// An input bin: one of the five options the Print Schema's `JobInputBin` names for every
/// printer, which a ticket can state without reading the queue (ADR 4870), or one the queue's own
/// `PrintCapabilities` offers ([`crate::capabilities`], ADR 4949).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tray {
    /// `psk:AutoSelect`: "Device will automatically choose best option based on configuration" —
    /// with each sheet's own `PageMediaSize`, the bin that holds the paper the sheet asks for,
    /// which is §12.2 Table 147's `/PickTrayByPDFSize`.
    Auto,
    /// `psk:Manual`: the default manual feed.
    Manual,
    /// `psk:Cassette`: a cassette.
    Cassette,
    /// `psk:Tractor`: a tractor feed.
    Tractor,
    /// `psk:AutoSheetFeeder`: an inkjet printer's sheet feeder.
    SheetFeeder,
    /// A bin the queue's `PrintCapabilities` offers, stated under the feature that offers it: a
    /// driver's own ("Tray 2"), or one of the five above where the queue was read for it.
    Offered(InputBin),
}

impl Tray {
    /// The Print Schema keyword of one of the five, without its prefix (`Cassette`); `None` for a
    /// bin the queue offered, which is named in its own namespace.
    #[must_use]
    pub fn keyword(&self) -> Option<&'static str> {
        Some(match self {
            Self::Auto => "AutoSelect",
            Self::Manual => "Manual",
            Self::Cassette => "Cassette",
            Self::Tractor => "Tractor",
            Self::SheetFeeder => "AutoSheetFeeder",
            Self::Offered(_) => return None,
        })
    }

    /// The feature the ticket states it under, and the namespace its option is in.
    fn feature(&self) -> (&'static str, &str) {
        match self {
            Self::Offered(bin) => (bin.feature.keyword(), bin.namespace.as_str()),
            _ => ("psk:JobInputBin", KEYWORDS),
        }
    }
}

/// The paper one sheet asks for in its own page ticket (ADR 4870), where a job takes each page's
/// paper from the page (§12.2 Table 147's `/PickTrayByPDFSize`): its size, and how it lies.
///
/// A turned page asks for the paper a tray holds, turned, rather than for a paper wider than it is
/// tall: Letter in landscape is the sheet a printer has, and one 11 by 8.5 inches in portrait is a
/// custom size it may refuse (ADR 9670).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SheetMedia {
    /// `psk:PageMediaSize`, portrait.
    pub size: MediaSize,
    /// `psk:PageOrientation`.
    pub orientation: Orientation,
}

/// A sheet's paper size, `psk:PageMediaSize`, in portrait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaSize {
    /// One of the six named sizes.
    Named(Paper),
    /// `psk:CustomMediaSize`, width and height in microns, the width the shorter.
    Custom {
        /// `psk:PageMediaSizeMediaSizeWidth`, microns.
        width: u32,
        /// `psk:PageMediaSizeMediaSizeHeight`, microns.
        height: u32,
    },
}

impl SheetMedia {
    /// The media of a sheet `width` by `height` points: how the sheet lies, and the named size its
    /// portrait is within half a point of, else that size in microns.
    #[must_use]
    pub fn of_sheet(width: f32, height: f32) -> Self {
        let (short, long) = (width.min(height), width.max(height));
        let named = Paper::ALL.into_iter().find(|paper| {
            let (w, h) = paper.points();
            (w - short).abs() <= 0.5 && (h - long).abs() <= 0.5
        });
        Self {
            size: named.map_or_else(
                || MediaSize::Custom {
                    width: microns(short),
                    height: microns(long),
                },
                MediaSize::Named,
            ),
            orientation: Orientation::of_sheet(width, height),
        }
    }
}

/// Points as whole microns: 25 400 microns to the inch, 72 points to the inch.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to u32's range and rounded first; a sheet is never near either end"
)]
fn microns(points: f32) -> u32 {
    (f64::from(points) * 25_400.0 / 72.0)
        .round()
        .clamp(0.0, f64::from(u32::MAX)) as u32
}

/// A paper by its Print Schema `PageMediaSize` keyword: the six sizes RFC 0017 section 4.2's `--paper`
/// takes by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paper {
    /// ISO 216 A3, `psk:ISOA3`.
    A3,
    /// ISO 216 A4, `psk:ISOA4`.
    A4,
    /// ISO 216 A5, `psk:ISOA5`.
    A5,
    /// North American Letter, `psk:NorthAmericaLetter`.
    Letter,
    /// North American Legal, `psk:NorthAmericaLegal`.
    Legal,
    /// North American Tabloid, `psk:NorthAmericaTabloid`.
    Tabloid,
}

impl Paper {
    /// The six, in `--paper`'s order.
    pub const ALL: [Self; 6] = [
        Self::A3,
        Self::A4,
        Self::A5,
        Self::Letter,
        Self::Legal,
        Self::Tabloid,
    ];

    /// Its width and height, portrait, in points (72 to the inch): ISO 216's A sizes in
    /// millimetres (A3 297 by 420, A4 210 by 297, A5 148 by 210) and ANSI's in inches (Letter 8.5
    /// by 11, Legal 8.5 by 14, Tabloid 11 by 17) — the sizes the Print Schema's keywords name by
    /// their `MediaSizeWidth` and `MediaSizeHeight` (`psk:ISOA4` is 210 000 by 297 000 microns).
    #[must_use]
    pub fn points(self) -> (f32, f32) {
        let millimetres = |w: f32, h: f32| (w * 72.0 / 25.4, h * 72.0 / 25.4);
        match self {
            Self::A3 => millimetres(297.0, 420.0),
            Self::A4 => millimetres(210.0, 297.0),
            Self::A5 => millimetres(148.0, 210.0),
            Self::Letter => (612.0, 792.0),
            Self::Legal => (612.0, 1008.0),
            Self::Tabloid => (792.0, 1224.0),
        }
    }

    /// The Print Schema keyword that names it.
    #[must_use]
    pub fn keyword(self) -> &'static str {
        match self {
            Self::A3 => "psk:ISOA3",
            Self::A4 => "psk:ISOA4",
            Self::A5 => "psk:ISOA5",
            Self::Letter => "psk:NorthAmericaLetter",
            Self::Legal => "psk:NorthAmericaLegal",
            Self::Tabloid => "psk:NorthAmericaTabloid",
        }
    }
}

/// The Print Schema keywords' namespace, bound to `psk` in every ticket this tree writes.
pub(crate) const KEYWORDS: &str =
    "http://schemas.microsoft.com/windows/2003/08/printing/printschemakeywords";

/// The prefix a ticket binds a queue's own bin namespace to ([`Tray::Offered`]): one the ticket
/// uses for nothing else.
const OFFERED: &str = "qbin";

/// A Print Schema `PrintTicket` document's opening, up to its first setting.
fn opening() -> String {
    opening_binding(None)
}

/// [`opening`], with `offered` bound to [`OFFERED`] where it is given. The binding is made on the
/// root, where a capabilities document makes its own (the framework's sample documents declare
/// every namespace there), so that a consumer that resolves a name only against the root's
/// declarations reads it too.
fn opening_binding(offered: Option<&str>) -> String {
    let binding = offered.map_or_else(String::new, |namespace| {
        format!(" xmlns:{OFFERED}=\"{}\"", escaped(namespace))
    });
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <psf:PrintTicket xmlns:psf=\"{FRAMEWORK}\" xmlns:psk=\"{KEYWORDS}\" \
         xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" \
         xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\"{binding} version=\"1\">"
    )
}

/// `text` escaped for an XML attribute value or element text.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// A `PrintTicket` that states no setting: the empty ticket section 17.1 attaches to a part for
/// which "no `PrintTicket` settings are specified" (\[S10.4]), whose content section 17.1.1 leaves
/// implementation-defined (ADR 4806). A Print Schema ticket with no feature and no parameter
/// changes nothing a consumer merges it over.
pub(crate) fn empty() -> String {
    let mut out = opening();
    out.push_str("</psf:PrintTicket>");
    out
}

/// A page's own `PrintTicket`: its paper, `media` (ADR 4870), and `profile`, a profile part of
/// the package, as ECMA-388 section
/// 15.1.7's output-ready profile: the clause lets a `PrintTicket` setting identify an ICC profile
/// "corresponding to a color space suitable for a particular device or device type".
///
/// The setting is the Print Schema's page-scoped pair, the `PageDeviceColorSpaceProfileURI`
/// parameter (a part name of this package) under the `PageDeviceColorSpaceUsage` feature's
/// `MatchToDefault`, whose consumer uses the profile as the device's colour space only where it
/// "determines that the profile ... can be used as a device color space profile" — section
/// 15.1.7's own condition, that the profile "is suitable for the output device conditions", left
/// where the clause leaves it (ADR 4705).
pub(crate) fn page(profile: Option<&str>, media: Option<SheetMedia>) -> String {
    let mut out = opening();
    // Writing to a `String` cannot fail.
    if let Some(profile) = profile {
        let profile = escaped(profile);
        let _ = write!(
            out,
            "<psf:Feature name=\"psk:PageDeviceColorSpaceUsage\">\
             <psf:Option name=\"psk:MatchToDefault\"/></psf:Feature>\
             <psf:ParameterInit name=\"psk:PageDeviceColorSpaceProfileURI\">\
             <psf:Value xsi:type=\"xsd:string\">{profile}</psf:Value></psf:ParameterInit>"
        );
    }
    match media.map(|media| media.size) {
        Some(MediaSize::Named(paper)) => {
            let _ = write!(
                out,
                "<psf:Feature name=\"psk:PageMediaSize\"><psf:Option name=\"{}\"/></psf:Feature>",
                paper.keyword()
            );
        }
        // The option's scored properties refer to its two parameters, and each parameter is set
        // by a `ParameterInit` of its own, the form `JobCopiesAllDocuments` is set by.
        Some(MediaSize::Custom { width, height }) => {
            let _ = write!(
                out,
                "<psf:Feature name=\"psk:PageMediaSize\"><psf:Option name=\"psk:CustomMediaSize\">\
                 <psf:ScoredProperty name=\"psk:MediaSizeWidth\">\
                 <psf:ParameterRef name=\"psk:PageMediaSizeMediaSizeWidth\"/></psf:ScoredProperty>\
                 <psf:ScoredProperty name=\"psk:MediaSizeHeight\">\
                 <psf:ParameterRef name=\"psk:PageMediaSizeMediaSizeHeight\"/></psf:ScoredProperty>\
                 </psf:Option></psf:Feature>\
                 <psf:ParameterInit name=\"psk:PageMediaSizeMediaSizeWidth\">\
                 <psf:Value xsi:type=\"xsd:integer\">{width}</psf:Value></psf:ParameterInit>\
                 <psf:ParameterInit name=\"psk:PageMediaSizeMediaSizeHeight\">\
                 <psf:Value xsi:type=\"xsd:integer\">{height}</psf:Value></psf:ParameterInit>"
            );
        }
        None => {}
    }
    if let Some(media) = media {
        out.push_str(media.orientation.feature());
    }
    out.push_str("</psf:PrintTicket>");
    out
}

impl Ticket {
    /// The ticket as a Print Schema `PrintTicket` document.
    #[must_use]
    pub fn markup(&self) -> String {
        let offered = self
            .tray
            .as_ref()
            .map(|tray| tray.feature().1)
            .filter(|namespace| *namespace != KEYWORDS);
        let mut out = opening_binding(offered);
        if let Some(copies) = self.copies {
            // Writing to a `String` cannot fail.
            let _ = write!(
                out,
                "<psf:ParameterInit name=\"psk:JobCopiesAllDocuments\">\
                 <psf:Value xsi:type=\"xsd:integer\">{copies}</psf:Value></psf:ParameterInit>"
            );
        }
        if let Some(duplex) = self.duplex {
            let option = match duplex {
                Duplex::Simplex => "psk:OneSided",
                Duplex::FlipShortEdge => "psk:TwoSidedShortEdge",
                Duplex::FlipLongEdge => "psk:TwoSidedLongEdge",
            };
            let _ = write!(
                out,
                "<psf:Feature name=\"psk:JobDuplexAllDocumentsContiguously\">\
                 <psf:Option name=\"{option}\"/></psf:Feature>"
            );
        }
        if let Some(paper) = self.paper {
            let _ = write!(
                out,
                "<psf:Feature name=\"psk:PageMediaSize\"><psf:Option name=\"{}\"/></psf:Feature>",
                paper.keyword()
            );
        }
        if let Some(orientation) = self.orientation {
            out.push_str(orientation.feature());
        }
        if let Some(collate) = self.collate {
            let option = if collate {
                "psk:Collated"
            } else {
                "psk:Uncollated"
            };
            let _ = write!(
                out,
                "<psf:Feature name=\"psk:JobCollateAllDocuments\">\
                 <psf:Option name=\"{option}\"/></psf:Feature>"
            );
        }
        if let Some(tray) = &self.tray {
            let (feature, namespace) = tray.feature();
            let prefix = if namespace == KEYWORDS {
                "psk"
            } else {
                OFFERED
            };
            let option = match tray {
                Tray::Offered(bin) => bin.name.as_str(),
                keyword => keyword.keyword().unwrap_or_default(),
            };
            let option = escaped(option);
            let _ = write!(
                out,
                "<psf:Feature name=\"{feature}\"><psf:Option name=\"{prefix}:{option}\"/>\
                 </psf:Feature>"
            );
        }
        out.push_str("</psf:PrintTicket>");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_147s_entries_become_print_schema_keywords() {
        let ticket = Ticket {
            copies: Some(3),
            duplex: Some(Duplex::FlipLongEdge),
            paper: Some(Paper::A4),
            orientation: Some(Orientation::Landscape),
            collate: None,
            tray: None,
        }
        .markup();
        assert!(ticket.contains("psk:ISOA4"), "{ticket}");
        assert!(
            ticket.contains(
                "<psf:Feature name=\"psk:PageOrientation\"><psf:Option name=\"psk:Landscape\"/>"
            ),
            "{ticket}"
        );
        assert!(ticket.contains(">3</psf:Value>"), "{ticket}");
        assert!(ticket.contains("psk:TwoSidedLongEdge"), "{ticket}");
        let silent = Ticket::default().markup();
        let collated = Ticket {
            collate: Some(true),
            tray: Some(Tray::Auto),
            ..Ticket::default()
        }
        .markup();
        assert!(
            collated.contains(
                "<psf:Feature name=\"psk:JobCollateAllDocuments\"><psf:Option name=\"psk:Collated\"/>"
            ),
            "{collated}"
        );
        assert!(
            collated.contains(
                "<psf:Feature name=\"psk:JobInputBin\"><psf:Option name=\"psk:AutoSelect\"/>"
            ),
            "{collated}"
        );
        assert!(!silent.contains("psf:Feature"), "{silent}");
    }

    /// 17 by 11 inches is Tabloid lying on its long side, and 1000 by 500 points a custom paper of
    /// 500 / 72 by 1000 / 72 inches — 176 389 by 352 778 microns at 25 400 to the inch — lying so;
    /// a square stands.
    #[test]
    fn a_turned_sheet_is_its_portrait_paper_in_landscape() {
        assert_eq!(
            SheetMedia::of_sheet(1224.0, 792.0),
            SheetMedia {
                size: MediaSize::Named(Paper::Tabloid),
                orientation: Orientation::Landscape,
            }
        );
        assert_eq!(
            SheetMedia::of_sheet(1000.0, 500.0),
            SheetMedia {
                size: MediaSize::Custom {
                    width: 176_389,
                    height: 352_778,
                },
                orientation: Orientation::Landscape,
            }
        );
        assert_eq!(
            SheetMedia::of_sheet(500.0, 500.0).orientation,
            Orientation::Portrait
        );
    }

    /// A queue's own bin is stated under the feature its `PrintCapabilities` offers it under, its
    /// namespace bound on the root (ADR 4949); one of the schema's own keeps `psk`.
    #[test]
    fn an_offered_bin_is_stated_in_its_own_namespace_under_its_own_feature() {
        let bin = InputBin {
            feature: crate::capabilities::BinFeature::Page,
            namespace: "http://schemas.example.com/printing/contoso?a&b".to_owned(),
            name: "Tray2".to_owned(),
            written: "ns0000:Tray2".to_owned(),
            display_name: Some("Tray 2".to_owned()),
        };
        let ticket = Ticket {
            tray: Some(Tray::Offered(bin.clone())),
            ..Ticket::default()
        }
        .markup();
        assert!(
            ticket.contains(" xmlns:qbin=\"http://schemas.example.com/printing/contoso?a&amp;b\" "),
            "{ticket}"
        );
        assert!(
            ticket.contains(
                "<psf:Feature name=\"psk:PageInputBin\"><psf:Option name=\"qbin:Tray2\"/>"
            ),
            "{ticket}"
        );
        let keyword = Ticket {
            tray: Some(Tray::Offered(InputBin {
                feature: crate::capabilities::BinFeature::Job,
                namespace: KEYWORDS.to_owned(),
                name: "Cassette".to_owned(),
                written: "psk:Cassette".to_owned(),
                ..bin
            })),
            ..Ticket::default()
        }
        .markup();
        assert!(!keyword.contains("xmlns:qbin"), "{keyword}");
        assert!(
            keyword.contains(
                "<psf:Feature name=\"psk:JobInputBin\"><psf:Option name=\"psk:Cassette\"/>"
            ),
            "{keyword}"
        );
    }

    /// ECMA-388 section 15.1.7's output-ready profile, named by its part.
    #[test]
    fn a_page_ticket_names_its_device_profile_under_match_to_default() {
        let ticket = page(Some("/Documents/1/Metadata/0.icc"), None);
        assert!(
            ticket.contains(
                "<psf:Feature name=\"psk:PageDeviceColorSpaceUsage\">\
                 <psf:Option name=\"psk:MatchToDefault\"/></psf:Feature>"
            ),
            "{ticket}"
        );
        assert!(
            ticket.contains(">/Documents/1/Metadata/0.icc</psf:Value>"),
            "{ticket}"
        );
    }

    #[test]
    fn xml_special_characters_in_tray_names_and_profiles_are_escaped() {
        let bin = InputBin {
            feature: crate::capabilities::BinFeature::Page,
            namespace: "http://schemas.example.com/printing/contoso".to_owned(),
            name: "Tray\"/><injected attr='&".to_owned(),
            written: "ns0000:Tray".to_owned(),
            display_name: None,
        };
        let ticket = Ticket {
            tray: Some(Tray::Offered(bin)),
            ..Ticket::default()
        }
        .markup();
        assert!(
            ticket.contains("name=\"qbin:Tray&quot;/&gt;&lt;injected attr=&apos;&amp;\""),
            "{ticket}"
        );
        for token in xmlparser::Tokenizer::from(ticket.as_str()) {
            assert!(token.is_ok(), "malformed ticket XML: {token:?} in {ticket}");
        }

        let page_ticket = page(Some("/Documents/1/<bad>&\"'"), None);
        assert!(
            page_ticket.contains(">/Documents/1/&lt;bad&gt;&amp;&quot;&apos;</psf:Value>"),
            "{page_ticket}"
        );
        for token in xmlparser::Tokenizer::from(page_ticket.as_str()) {
            assert!(
                token.is_ok(),
                "malformed page ticket XML: {token:?} in {page_ticket}"
            );
        }
    }
}
