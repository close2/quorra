//! ISO 32000-2 §14.11.5's output intents: which one is in force for a page, and what it is called.
//!
//! **One selection, two readers.** The interpreter asks which profile says what a page's device
//! colours mean (`crate::content`'s colour conversion, ADR 0272); a print asks which press the
//! document was prepared for, so that it can say what a print through this program does not do
//! with it (ADR 1932). Both are answered by `selected`, so the press a print names is always the
//! press whose profile the page was drawn through, and never a second reading of the same array
//! that could disagree with the first.
//!
//! **What a print does not do with it** is Table 401's own distinction. Its `/DestOutputProfile`
//! entry names two directions:
//!
//! > The output transformation uses the profile's "from CIE" information (BToA in ICC
//! > terminology); the "to CIE" (AToB) information may optionally be used to remap source colour
//! > values to some other destination colour space, such as for screen preview or hardcopy
//! > proofing.
//!
//! The screen takes the second direction. The first is built for a print that spools in the
//! press's colourants: [`press_on_page`] finds the press by the same selection, and
//! `pdf_colour::print_conversion` is the transformation (ADR 3909). A print through a toolkit's
//! RGB context still goes to paper as the screen's RGB, colour-managed by the print system — the
//! clause's permission exercised, "PDF processors are free to disregard it" — and a reader about to
//! print that way a document prepared for a press is owed the sentence (RFC 0009 §2.6,
//! `doc/questions/A254`).

use pdf_syntax::{Dictionary, Document, Object, Site};

use crate::colour::{ColourSpace, GreyReading, ProfileRead};
use crate::page::Pages;
use crate::refusal::{Fallback, Refusal, Refused, Told};

/// The output intent the colour of a page is drawn through, as a person would recognise it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputIntent {
    /// Table 401's `/S`, the output intent subtype — `GTS_PDFX`, `GTS_PDFA1`, `ISO_PDFE1` or an
    /// extension's — where the dictionary states it as a name.
    pub subtype: Option<String>,
    /// What to call the intended output condition, where the dictionary says, chosen in the order
    /// Table 401 ranks its strings for presentation; `Self::named` is the reading.
    pub condition: Option<String>,
}

impl OutputIntent {
    /// Reads the presentable half of one output intent dictionary.
    ///
    /// Table 401 ranks three strings. `/OutputCondition` is "the preferred method of defining such
    /// a string for presentation to the user"; `/OutputConditionIdentifier`, where it is
    /// human-readable, may stand in for that string; and `/Info` "shall be used for further human-readable identification". `Custom` is the
    /// table's own word for a condition that is not a registered standard, which names nothing to
    /// a person, so `/Info` is taken past it — wherever a producer wrote it, since one corpus
    /// document puts it in `/OutputCondition` too.
    fn named(document: &Document, dictionary: &Dictionary) -> Self {
        let text = |key: &str| {
            document
                .get_key(dictionary, key)
                .as_string()
                .map(pdf_syntax::text_string::text_string)
                .map(|text| text.trim().to_owned())
                .filter(|text| !text.is_empty() && text != "Custom")
        };
        Self {
            subtype: document
                .get_key(dictionary, "S")
                .as_name()
                .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned()),
            condition: text("OutputCondition")
                .or_else(|| text("OutputConditionIdentifier"))
                .or_else(|| text("Info")),
        }
    }
}

/// The output intent in force for one page: its dictionary, and the colour space its profile is.
pub(crate) struct Selected {
    /// The output intent dictionary the space was read from.
    pub(crate) dictionary: Dictionary,
    /// Its `/DestOutputProfile`, parsed.
    pub(crate) space: ColourSpace,
}

/// One thing reading a page's output intents had to say, and which colours it is about.
///
/// The page is told it where it paints one of them, and not otherwise: §14.11.5 leaves a processor
/// "free to disregard" an intent, and a page the intent decides nothing of has lost nothing
/// (ADR 10523).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct News {
    /// What there is to say.
    pub(crate) told: Told,
    /// How many components the intent's profile has, or its stream states in `/N` where the profile
    /// was not used: whose device colours it decides. `None` where neither says.
    pub(crate) components: Option<usize>,
}

/// Reads the output intent in force for this page, where one names a usable profile.
///
/// Only a profile whose own space is one a PDF can name is useful here; an output intent
/// for a device with some other colourant model says nothing about `DeviceCMYK`.
///
/// **The array has two homes and the page's wins**, which is §14.11.5 in its own words:
///
/// > The optional OutputIntents entry in the document catalog dictionary (see 7.7.2, "Document
/// > catalog dictionary") or a Page dictionary (see 7.7.3.3, "Page objects") holds an array of
/// > output intent dictionaries, each describing the colour reproduction characteristics of a
/// > possible output device.
///
/// and, two paragraphs later, the sentence that decides between them:
///
/// > The data in an output intent dictionary shall be for informational purposes only, and PDF
/// > processors are free to disregard it. If a PDF processor chooses to respect output intents,
/// > then when processing a page that has an associated (page-level) output intent, that
/// > page-level output intent shall be used.
///
/// This tree does choose to respect them — that is what this function is — so the `shall` binds it,
/// and both homes are read (ADR 0821). A page-level array is rare — `doc/pdf.js` holds none and
/// `doc/corpora`'s PDF 2.0 examples hold one; what the second home gives is that a document *can* say per page what its
/// device colours mean, which is the construction `pdf_transform::merge` writes when two sources'
/// catalog intents disagree.
///
/// **A page that states an output intent has one, profile or not.** Table 401 makes
/// `/DestOutputProfile` optional where `/OutputConditionIdentifier` names a registered condition,
/// so a page-level intent without a profile this tree can read is still the page's intent, and
/// the catalog's — another press — is not borrowed in its place: the page draws through no
/// intent's profile (`None`) and [`in_force_on_pages`] names the page's condition.
pub(crate) fn selected(document: &Document, page: Option<&Dictionary>) -> Option<Selected> {
    selected_remembering(document, page, None, &mut Vec::new())
}

/// [`selected`], with each profile asked of the open document's memo before it is decoded and
/// parsed, and kept there after (review 2327 H02, ADR 3999): every page of a PDF/A or PDF/X file
/// names the same intent, and its profile is commonly a press's of a megabyte or more. `across` is
/// the interpretation's per-document cache, whose memo is made only where a profile is asked for.
///
/// What reading the profiles had to say is added to `told`: one that is damaged or no profile leaves
/// the device colours it was to decide without the statement their producer made of them, which the
/// reader of a page that paints one is owed (ADR 10477, [`News`]).
pub(crate) fn selected_remembering(
    document: &Document,
    page: Option<&Dictionary>,
    across: Option<&crate::content::FontCache>,
    told: &mut Vec<News>,
) -> Option<Selected> {
    if let Some(page) = page {
        let own = document.get_key(page, "OutputIntents");
        if first_intent(document, &own).is_some() {
            return first_usable(document, &own, across, told);
        }
    }
    // not a repair: an unreadable catalog declines (None), the answer for a document with no
    //   `/OutputIntents`; the catalog's own failure is recorded where the page tree reads it
    //   (CATALOG_UNREADABLE).
    let catalog = document.catalog().ok()?;
    first_usable(
        document,
        &document.get_key(&catalog, "OutputIntents"),
        across,
        told,
    )
}

/// The first output intent dictionary of an array, whatever it states — what makes a page have a
/// page-level output intent at all.
fn first_intent(document: &Document, intents: &Object) -> Option<Dictionary> {
    intents
        .as_array()?
        .iter()
        .find_map(|intent| document.resolve(intent).as_dict().cloned())
}

/// What `DeviceGray` means on a page whose output intent in force is `selected`: the intent's
/// black ink alone where its profile is a CMYK one, whatever the intent's subtype and in either
/// view, and this reader's neutral grey otherwise.
///
/// **The clause chain.** §14.11.5 makes the intent's profile the means of a screen preview:
///
/// > the "to CIE" (AToB) information may optionally be used to remap source colour values to
/// > some other destination colour space, such as for screen preview or hardcopy proofing.
///
/// This reader already previews the stated press for `DeviceCMYK` that way (ADR 0272). A
/// `DeviceGray` colour reaches the press first, and §10.3.2 states what a grey becomes on a
/// device whose native colour space is CMYK:
///
/// > If the native device colour space is CMYK, then converting colours in the DeviceGray colour
/// > space to that CMYK should follow the method described in 10.4.2.3 , ' Conversion between
/// > DeviceGray and DeviceCMYK".
///
/// §10.4.2.3's method is black `1 − gray` and no other ink, which is `GreyReading::IntentBlack`.
/// On §10.8.3's simulated press the device *is* that CMYK one and the sentence binds (ADR 2758).
/// On the screen the processor previews that device, and whether a grey is previewed through it
/// is the "may optionally" left open: the owner chose that it is (`doc/questions/A810`, ADR
/// 2765), so `0 g` and `0 0 0 1 k` draw alike on screen as they do on the press, and a PDF/X
/// file and a PDF/A file behave alike. In a PDF/A file under a CMYK intent ISO 19005-2 and -4
/// section 6.2.4.3 ask the same of a conforming reader (paraphrased, `doc/third-party-data.md`;
/// ADR 2712), which this rule now covers without reading the file's identification.
///
/// A 'GRAY' intent already stands in for the family by its component count, and an 'RGB' one
/// leaves the grey this reader's — on screen; on §10.8.3's simulated press a page with no CMYK
/// intent is separated on the assumed inks, and `content::colour::output_intent_reading` reads
/// its grey as that press's black (ADR 3655). `DefaultGray` is the resources' to answer, where the device
/// family is resolved (`ColourSpace::device_family`), so it outranks this and is not asked here.
pub(crate) fn grey_reading(selected: &Selected) -> GreyReading {
    if matches!(&selected.space, ColourSpace::Icc { profile } if profile.channels() == 4) {
        GreyReading::IntentBlack
    } else {
        GreyReading::Device
    }
}

/// The first output intent of an array that names a profile this tree can parse.
///
/// §14.11.5 NOTE 1:
///
/// > The choice of which output intent to use in a given workflow is outside the scope of ISO
/// > 32000-2 and therefore PDF intentionally does not include a selector for choosing a
/// > particular output intent from within the PDF file.
///
/// With no selector stated, the first usable one is taken. A profile whose stream decoded to its
/// end is usable whatever a check value says of it: an intent states no alternative to draw
/// instead, so declining it would lose what the producer said of every device colour (ADR 10522).
/// A profile passed over because it is damaged is said in `told` whether or not a later intent's
/// is used; one this reader's own limits refused is said where none is, since the page is then
/// drawn without any.
fn first_usable(
    document: &Document,
    intents: &Object,
    across: Option<&crate::content::FontCache>,
    told: &mut Vec<News>,
) -> Option<Selected> {
    use crate::content::document_memo::ProfileKey;
    let mut refused = Vec::new();
    for intent in intents.as_array()? {
        let intent = document.resolve(intent);
        let Some(dict) = intent.as_dict() else {
            continue;
        };
        // Only a profile an object names is remembered: the object is what the memo's key can
        // name, and a profile written in place is in no other page's dictionary anyway.
        let remembered = across.zip(dict.get("DestOutputProfile").and_then(Object::as_reference));
        if let Some((fonts, id)) = remembered
            && let Some((space, said)) = fonts.memo().profile(document, ProfileKey::Intent(id))
        {
            let components = Some(space.components());
            told.extend(said.into_iter().map(|told| News { told, components }));
            return Some(Selected {
                dictionary: dict.clone(),
                space,
            });
        }
        // not a repair: Table 401 makes the entry optional, and an intent without one names its
        // condition alone.
        let Some(stated) = dict.get("DestOutputProfile") else {
            continue;
        };
        let site = stated.as_reference().map_or(Site::WholeFile, Site::Object);
        let mut said = Vec::new();
        let resolved = document.resolve(stated);
        let read = match &resolved {
            // not a repair: §7.3.9 makes a null value and an absent entry the same.
            Object::Null => continue,
            // The bytes ride along, shared with the decoded stream, for a print job that sends a
            // `DeviceCMYK` colour under the profile it was drawn through (ADR 4621), as an
            // `ICCBased` space's do (ADR 4625 point 2).
            Object::Stream(stream) => ColourSpace::read_profile_stream(document, stated, stream),
            _ => ProfileRead {
                profile: None,
                over: None,
                repaired: vec![&pdf_colour::repair::ICC_PROFILE_UNUSABLE],
                doubted: false,
            },
        };
        let mut repaired = read.repaired;
        if read.doubted && read.profile.is_some() {
            repaired.push(&crate::repair::OUTPUT_INTENT_PROFILE_DOUBTED);
        }
        if let Some(over) = read.over {
            document.record_cut(over.cut_at(site));
        }
        for class in &repaired {
            // The class of an `ICCBased` space's profile says that its alternate was drawn, which
            // an intent has none of.
            let class = if class.name == pdf_colour::repair::ICC_PROFILE_UNUSABLE.name {
                &crate::repair::OUTPUT_INTENT_PROFILE_UNUSABLE
            } else {
                *class
            };
            document.record_repair(class, site);
            said.push(Told::Repaired(class));
        }
        let Some(profile) = read.profile else {
            let components = resolved
                .as_stream()
                .and_then(|stream| document.integer_key(&stream.dict, "N"))
                // not a repair: an `/N` Table 65 does not admit says nothing of the count.
                .and_then(|count| usize::try_from(count).ok())
                .filter(|count| matches!(count, 1 | 3 | 4));
            if said.is_empty() {
                let told = Told::Refused(Refusal {
                    refused: Refused::Profile,
                    bound: read.over.map(|over| over.bound.name),
                    fallback: Fallback::WithoutTheIntent,
                });
                refused.push(News { told, components });
            }
            told.extend(said.into_iter().map(|told| News { told, components }));
            continue;
        };
        let components = Some(profile.channels());
        // An `ICCBased` space may name the same stream, and its colours are not the family's.
        let space = ColourSpace::Icc {
            profile: profile.of_its_own(),
        };
        if let Some((fonts, id)) = remembered {
            fonts
                .memo()
                .keep_profile(document, ProfileKey::Intent(id), &space, &said);
        }
        told.extend(said.into_iter().map(|told| News { told, components }));
        return Some(Selected {
            dictionary: dict.clone(),
            space,
        });
    }
    told.extend(refused);
    None
}

/// The press a print of one page converts into: its output intent's `/DestOutputProfile`, where
/// that profile is of four components.
#[derive(Debug, Clone)]
pub struct PrintPress {
    /// The profile, parsed.
    pub profile: std::sync::Arc<crate::icc::Profile>,
    /// The profile's bytes as the stream decodes, so that a spool can state what its colourants
    /// mean in the same profile it converted them through.
    pub bytes: std::sync::Arc<[u8]>,
    /// What to call the press, as a person would recognise it.
    pub intent: OutputIntent,
    /// Whether the page's group composites in this press (§11.4.7), so that its drawing is
    /// already the press's own components and §8.6.5.7's conversion "from 4 components to 3 and
    /// back to 4" need not be made: a print then writes the drawn components as they are, and
    /// converts only a page drawn in another space (ADR 9142).
    pub drawn_in: bool,
}

/// The press a print of one page converts into, where the page is drawn through one.
///
/// The selection is `selected`'s, so the press a print converts into is always the one the
/// page was drawn through. Table 401 names the direction a print takes through it — "the output
/// transformation uses the profile's 'from CIE' information (BToA in ICC terminology)" — and
/// `pdf_colour::print_conversion` is that transformation; this only finds the profile.
///
/// `None` where the page is drawn through no intent, where its intent's profile is not of four
/// components, and for a page index past the last page. **Off every launch path**: a print asks
/// it once a page, after the person has asked to print.
///
/// `state` is the view the page is interpreted under, so that [`PrintPress::drawn_in`] answers
/// for the same device: under [`crate::view::OutputDevice::IntentPress`] a page that states no
/// blending space composites in this press (§11.4.7, ADR 9174).
#[must_use]
pub fn press_on_page(
    document: &Document,
    index: usize,
    state: &crate::view::ViewState,
) -> Option<PrintPress> {
    let page = Pages::new(document).get(index)?;
    let chosen = selected(document, Some(&page.dict))?;
    let ColourSpace::Icc { profile } = chosen.space else {
        return None;
    };
    if profile.channels() != 4 {
        return None;
    }
    // Decoded a second time rather than carried on `Selected`: the interpreter's selection runs
    // on every page drawn and needs only the parsed profile, and a print asks this once a page.
    let bytes = document
        .get_key(&chosen.dictionary, "DestOutputProfile")
        .as_stream()
        .and_then(|stream| document.decoded_stream_data(stream))?;
    // §11.4.7: "if the colour spaces are not equivalent" the page is converted into the device's;
    // a page group compositing in this same profile is equivalent, and is written as drawn.
    let drawn_in =
        crate::content::page_group_press(document, &page, state) == Some(profile.identity());
    Some(PrintPress {
        profile,
        bytes: std::sync::Arc::from(bytes.as_ref()),
        intent: OutputIntent::named(document, &chosen.dictionary),
        drawn_in,
    })
}

/// Every output intent some page of the document is drawn through, each once, in page order.
///
/// Empty for a document whose pages draw through none, which is every document that states no
/// `/OutputIntents` with a readable profile. A page-level array is rare (`doc/corpora`'s PDF 2.0
/// examples hold one) and wins for its own page only, so the catalog's answer is read once and a
/// page is asked its own question only where it states an array of its own.
///
/// **Off every launch path**: this reads each page's dictionary, which a print does once before it
/// starts and an open never does.
#[must_use]
pub fn in_force_on_pages(document: &Document) -> Vec<OutputIntent> {
    // not a repair: an unreadable catalog declines, as in `selected` (CATALOG_UNREADABLE).
    let catalog = document
        .catalog()
        .ok()
        .and_then(|catalog| {
            first_usable(
                document,
                &document.get_key(&catalog, "OutputIntents"),
                None,
                &mut Vec::new(),
            )
        })
        .map(|selected| OutputIntent::named(document, &selected.dictionary));
    let pages = Pages::new(document);
    let mut found: Vec<OutputIntent> = Vec::new();
    for index in 0..pages.len() {
        let Some(page) = pages.get(index) else {
            continue;
        };
        // The page's own where it states one, read as [`selected`] reads it: the intent it is
        // drawn through, or its first where it names no profile this tree reads.
        let stated = document.get_key(&page.dict, "OutputIntents");
        let own = first_usable(document, &stated, None, &mut Vec::new())
            .map(|selected| selected.dictionary)
            .or_else(|| first_intent(document, &stated))
            .map(|dictionary| OutputIntent::named(document, &dictionary));
        if let Some(intent) = own.or_else(|| catalog.clone())
            && !found.contains(&intent)
        {
            found.push(intent);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{OutputIntent, in_force_on_pages, press_on_page, selected};
    use pdf_syntax::Document;

    /// The sRGB profile this project ships for `pdf_archive_convert` (ADR 1153), so that the
    /// selection below reads a real profile and not one shaped to pass it.
    fn profile() -> Vec<u8> {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../data/icc/sRGB2014.icc"
        ))
        .to_vec()
    }

    /// A real press profile, carried for the archive's press conversions (`data/icc/PROVENANCE.md`).
    fn press() -> Vec<u8> {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../data/icc/GRACoL2006_Coated1v2.icc"
        ))
        .to_vec()
    }

    /// A print converts into the page's own press where it states one, the catalog's otherwise,
    /// and into none where the intent in force is a three-component profile (Table 401's "from
    /// CIE" direction needs a press to land in).
    #[test]
    fn a_print_converts_into_the_press_the_page_is_drawn_through() {
        let document = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OutputIntents [<< /Type /OutputIntent /S /GTS_PDFX \
             /DestOutputProfile 3 0 R >>] >>",
            "<< /Type /Pages /Kids [4 0 R 5 0 R] /Count 2 >>",
            "PROFILE",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /OutputIntents [<< /Type \
             /OutputIntent /S /GTS_PDFX /DestOutputProfile 6 0 R >>] >>",
            "PRESS",
        ]);
        let state = crate::view::ViewState::of(&document);
        assert!(press_on_page(&document, 0, &state).is_none());
        let page_press = press_on_page(&document, 1, &state).expect("the page's own press");
        assert_eq!(page_press.profile.channels(), 4);
        assert!(page_press.profile.is_bidirectional());
        assert_eq!(page_press.bytes.as_ref(), press().as_slice());
        assert_eq!(page_press.intent.subtype.as_deref(), Some("GTS_PDFX"));
        assert!(press_on_page(&document, 2, &state).is_none());
    }

    /// §11.4.7 and §11.7.2: a page whose group states `/DeviceCMYK` under a four-component intent
    /// composites in that intent's press, so its print is drawn in it and nothing is converted
    /// (ADR 9142). A page with no group composites in the device's three components, and one whose
    /// group is RGB in those of its own; both are converted into the press at the output.
    #[test]
    fn a_page_whose_group_composites_in_the_press_is_drawn_in_it() {
        let document = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OutputIntents [<< /Type /OutputIntent /S /GTS_PDFX \
             /DestOutputProfile 3 0 R >>] >>",
            "<< /Type /Pages /Kids [4 0 R 5 0 R 6 0 R] /Count 3 >>",
            "PRESS",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Group << /S /Transparency \
             /CS /DeviceCMYK >> >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Group << /S /Transparency \
             /CS /DeviceRGB >> >>",
        ]);
        let state = crate::view::ViewState::of(&document);
        let drawn_in = |index| {
            press_on_page(&document, index, &state)
                .expect("the catalog's press")
                .drawn_in
        };
        assert!(
            drawn_in(0),
            "a /DeviceCMYK page group composites in the intent's press"
        );
        assert!(
            !drawn_in(1),
            "a page with no group composites in the device's components"
        );
        assert!(
            !drawn_in(2),
            "an RGB page group composites in three components"
        );
    }

    /// §11.4.7: "The page group's initial blending colour space is inherited from the native
    /// colour space of the actual, assumed or simulated output device." Drawn for the press its
    /// intent describes, a page with no group, and one whose group states no `/CS`, composite in
    /// that press, while a page whose group states RGB keeps it — the clause's "unless" (ADR 9174).
    #[test]
    fn a_page_stating_no_blending_space_is_drawn_in_the_press_it_prints_on() {
        let document = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OutputIntents [<< /Type /OutputIntent /S /GTS_PDFX \
             /DestOutputProfile 3 0 R >>] >>",
            "<< /Type /Pages /Kids [4 0 R 5 0 R 6 0 R] /Count 3 >>",
            "PRESS",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Group << /S /Transparency >> >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Group << /S /Transparency \
             /CS /DeviceRGB >> >>",
        ]);
        let mut state = crate::view::ViewState::of(&document);
        assert!(state.set_output_device(crate::view::OutputDevice::IntentPress));
        let drawn_in = |index| {
            press_on_page(&document, index, &state)
                .expect("the catalog's press")
                .drawn_in
        };
        assert!(drawn_in(0), "a page with no group inherits the press");
        assert!(drawn_in(1), "a group with no /CS inherits the press");
        assert!(!drawn_in(2), "an RGB page group keeps its own space");
    }

    /// Builds a document from object bodies numbered from 1; object 1 is the catalog. A body
    /// containing `PROFILE` becomes a stream holding [`profile`]'s bytes.
    fn document(objects: &[&str]) -> Document {
        use std::fmt::Write as _;
        let mut out: Vec<u8> = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let number = index.saturating_add(1);
            if *body == "PROFILE" || *body == "PRESS" {
                let (data, components) = if *body == "PRESS" {
                    (press(), 4)
                } else {
                    (profile(), 3)
                };
                out.extend_from_slice(
                    format!(
                        "{number} 0 obj\n<< /N {components} /Length {} >>\nstream\n",
                        data.len()
                    )
                    .as_bytes(),
                );
                out.extend_from_slice(&data);
                out.extend_from_slice(b"\nendstream\nendobj\n");
            } else {
                out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
            }
        }
        let xref_at = out.len();
        let mut tail = String::new();
        let _ = write!(
            tail,
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len().saturating_add(1)
        );
        for offset in &offsets {
            let _ = writeln!(tail, "{offset:010} 00000 n ");
        }
        let _ = write!(
            tail,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            objects.len().saturating_add(1)
        );
        out.extend_from_slice(tail.as_bytes());
        Document::open(out).expect("a valid file")
    }

    /// The fixture's profile parses, so that the tests below are about the selection and not about
    /// a profile this tree would refuse — the control trap 13 asks for.
    #[test]
    fn the_fixture_profile_is_one_this_tree_reads() {
        assert!(crate::icc::Profile::parse(&profile()).is_some());
    }

    /// Table 401's ranking of its strings for presentation: `/OutputCondition` first, then a
    /// human-readable identifier, then `/Info` past the table's own `Custom`.
    #[test]
    fn the_condition_is_named_in_the_order_table_401_ranks_its_strings() {
        let named = |intent: &str| {
            let document = document(&[
                &format!(
                    "<< /Type /Catalog /Pages 2 0 R /OutputIntents [<< /Type /OutputIntent \
                     /DestOutputProfile 3 0 R {intent} >>] >>"
                ),
                "<< /Type /Pages /Kids [4 0 R] /Count 1 >>",
                "PROFILE",
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            ]);
            in_force_on_pages(&document)
        };
        assert_eq!(
            named(
                "/S /GTS_PDFX /OutputCondition (Coated FOGRA39) /OutputConditionIdentifier (FOGRA39)"
            ),
            [OutputIntent {
                subtype: Some("GTS_PDFX".to_owned()),
                condition: Some("Coated FOGRA39".to_owned()),
            }]
        );
        assert_eq!(
            named("/S /GTS_PDFA1 /OutputConditionIdentifier (sRGB IEC61966-2.1)")[0].condition,
            Some("sRGB IEC61966-2.1".to_owned())
        );
        assert_eq!(
            named("/S /GTS_PDFA1 /OutputConditionIdentifier (Custom) /Info (House press)")[0]
                .condition,
            Some("House press".to_owned())
        );
        assert_eq!(
            named("/S /GTS_PDFA1 /OutputConditionIdentifier (Custom)")[0].condition,
            None
        );
    }

    /// An intent with no readable profile is not the one in force — the interpreter would not draw
    /// through it — and a later one in the array is (NOTE 1's first usable one).
    #[test]
    fn an_intent_without_a_readable_profile_is_passed_over_as_the_interpreter_passes_it() {
        let document = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OutputIntents [\
             << /S /GTS_PDFX /OutputCondition (Unread) >> \
             << /S /GTS_PDFX /OutputCondition (Read) /DestOutputProfile 3 0 R >>] >>",
            "<< /Type /Pages /Kids [4 0 R] /Count 1 >>",
            "PROFILE",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        ]);
        let found = in_force_on_pages(&document);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].condition.as_deref(), Some("Read"));
        let catalog = document.catalog().expect("a catalog");
        let page = document
            .get_key(&catalog, "Pages")
            .as_dict()
            .map(|pages| document.get_key(pages, "Kids"))
            .and_then(|kids| kids.as_array().and_then(|kids| kids.first().cloned()))
            .map(|kid| document.resolve(&kid))
            .and_then(|page| page.as_dict().cloned())
            .expect("the page");
        assert!(selected(&document, Some(&page)).is_some());
    }

    /// §14.11.5's "that page-level output intent shall be used": a page stating its own array is
    /// drawn through it, the others through the catalog's, and each is named once.
    #[test]
    fn a_page_level_intent_wins_for_its_page_and_each_intent_is_named_once() {
        let document = document(&[
            "<< /Type /Catalog /Pages 2 0 R /OutputIntents [\
             << /S /GTS_PDFX /OutputCondition (Catalog press) /DestOutputProfile 3 0 R >>] >>",
            "<< /Type /Pages /Kids [4 0 R 5 0 R 6 0 R] /Count 3 >>",
            "PROFILE",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /OutputIntents [\
             << /S /GTS_PDFX /OutputCondition (Page press) /DestOutputProfile 3 0 R >>] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        ]);
        let names: Vec<_> = in_force_on_pages(&document)
            .into_iter()
            .filter_map(|intent| intent.condition)
            .collect();
        assert_eq!(names, ["Catalog press", "Page press"]);
    }

    /// A document that states no output intent draws through none and names none.
    #[test]
    fn a_document_with_no_output_intent_names_none() {
        let document = document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
        ]);
        assert_eq!(in_force_on_pages(&document), [] as [OutputIntent; 0]);
    }
}
