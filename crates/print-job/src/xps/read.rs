//! An XPS package read back into display lists: the half of check 3 that runs on any machine
//! (ADR 4428 point 1).
//!
//! **It reads what [`super::write()`] writes, and refuses everything else.** It is not an XPS
//! consumer: it is the inverse of one writer, so that `render-cpu` can draw what the package says
//! and the drawing be compared with the oracle's. Every construct the writer emits has exactly one
//! reading here, and markup in any other shape is a [`ReadError`], never a guess.
//!
//! What ECMA-388 leaves to its consumer is decided once, as the writer's markup assumes it:
//! every image is read as smoothed (`/Interpolate true`), since section 18 states no filter and a
//! consumer resamples as it likes; and a group canvas is read as isolated, non-knockout and
//! `Normal`, which is section 18.5's composition.
//!
//! The package is bytes handed over from elsewhere, so every size is bounded by [`Limits`]: the
//! inflated parts, the decoded images, the elements and their depth.

use std::collections::HashMap;
use std::sync::Arc;

use pdf_render::lattice_reach::Reach;
use pdf_render::paint::{BlendMode, Image, ImageSource, SampleAlpha};
use pdf_render::{
    Clip, ClipId, Color, Command, Corners, DisplayList, FillRule, LineCap, LineJoin, Paint, Path,
    PathCommand, Point, Ramp, Rect, Shading, ShadingKind, Size, SoftMask, SoftMaskId, SoftMaskKind,
    Stop, Stroke, Transform, Triangle,
};

use super::markup::{self, SyntaxError, parse_colour, parse_matrix, parse_path_data};
use super::names;
use super::zip::{self, ZipError};

/// The bounds a read keeps to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The most bytes all parts may inflate to together.
    pub package_bytes: u64,
    /// The most bytes one image may decode to.
    pub image_bytes: usize,
    /// The most elements one part may hold.
    pub elements: usize,
    /// The deepest element nesting one part may hold.
    pub depth: usize,
    /// Whether a JPEG part a job passed through (ADR 4493) is decoded, by `pdf-sandbox` as the
    /// writer validated it. A reader that cannot start the sandbox's worker — a fuzzer — sets it
    /// false, and a JPEG part is then read as far as its markers and refused.
    pub decode_jpeg: bool,
}

impl Default for Limits {
    /// Four gibibytes of parts, a gibibyte per image, ECMA-388 section 18.2's million elements a
    /// page, and nesting enough for its sixteen canvases with their property elements.
    fn default() -> Self {
        Self {
            package_bytes: 4 << 30,
            image_bytes: 1 << 30,
            elements: 1_000_000,
            depth: 256,
            decode_jpeg: true,
        }
    }
}

/// Why a package did not read.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ReadError {
    /// The container is not one the writer makes.
    #[error(transparent)]
    Zip(#[from] ZipError),
    /// A part the package's relationships name is not in it.
    #[error("the part {0} is missing")]
    Missing(String),
    /// A part is not well-formed XML, or not UTF-8.
    #[error("the part {part} is not XML this writer makes: {reason}")]
    Xml {
        /// Which part.
        part: String,
        /// What the tokenizer said.
        reason: String,
    },
    /// A part holds more elements, or deeper, than [`Limits`] allows.
    #[error("the part {0} is past the reader's limits")]
    PastLimits(String),
    /// An element or attribute the writer never writes.
    #[error("unexpected markup: {0}")]
    Unexpected(String),
    /// A value in an attribute.
    #[error(transparent)]
    Syntax(#[from] SyntaxError),
    /// An image part.
    #[error("the image {part} does not decode: {reason}")]
    Image {
        /// Which part.
        part: String,
        /// What the decoder said.
        reason: String,
    },
    /// A page's clip or soft mask table is full: the display list's refusal.
    #[error("a page's clip or mask table is full: {0}")]
    Table(pdf_render::DisplayListError),
    /// A font part (ADR 4422).
    #[error("the font {part} does not read: {reason}")]
    Font {
        /// Which part.
        part: String,
        /// What the font reader said.
        reason: crate::xps::FontError,
    },
    /// A markup reference to another part that is not a relative-path reference: ECMA-388
    /// sections 9.1.2 to 9.1.4 require each `DocumentReference`, `PageContent`, `Glyphs` and
    /// `ImageBrush` to reference its part "by relative URI" (\[M2.80] to \[M2.82]), and
    /// Windows' `OpenXPS` object model refuses a package that does not
    /// (`XPS_E_ABSOLUTE_REFERENCE`, ADR 4549).
    #[error("the part {part} references {reference}, which is not a relative-path reference")]
    NotRelative {
        /// The part whose markup holds the reference.
        part: String,
        /// The reference as written.
        reference: String,
    },
}

/// One glyph of a `<Glyphs>` run read back: the text its cluster carries and where it stands.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadGlyph {
    /// The UTF-16 code units of `UnicodeString` its cluster maps to it, empty for a glyph after
    /// the first of its cluster and for a run with no `UnicodeString`.
    pub text: String,
    /// The centre of the glyph's outline (its origin where the outline is empty), in the list's
    /// space: where check 1 asks whether a field's text stands inside the field.
    pub centre: Point,
}

/// A page read back: its list, and the text of its glyph runs in the order the page drew them.
#[derive(Debug, Clone)]
pub struct ReadPage {
    /// The page's commands.
    pub list: DisplayList,
    /// Every glyph of every `<Glyphs>` run on it.
    pub glyphs: Vec<ReadGlyph>,
    /// The profile part the page's own `PrintTicket` names as ECMA-388 section 15.1.7's
    /// output-ready profile, by its part name; `None` where the page has no ticket (ADR 4705).
    pub device_profile: Option<String>,
    /// The sheet — the `FixedPage`, counted from zero — the page is on: its own index where every
    /// page is on a sheet of its own, and shared where pages are placed several to a sheet (ADR
    /// 4869), each of which is read as a page of its own in its own space.
    pub sheet: usize,
    /// The enclosing `FixedPage`'s size in points.
    pub sheet_size: Size,
    /// Transforms a point in `list`'s cell space into the enclosing sheet's point space (origin at
    /// the sheet's lower-left corner); identity when the page occupies its own sheet unscaled.
    pub on_sheet: Transform,
}

/// A part's XML as a tree: the element's local name (with any `x:` prefix kept, as `x:Key`),
/// its attributes and its children.
#[derive(Debug, Default)]
struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Element>,
    /// Character data: only a `PrintTicket`'s `psf:Value` holds any (`crate::ticket`).
    text: Option<String>,
}

impl Element {
    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    fn required(&self, name: &str) -> Result<&str, ReadError> {
        self.attribute(name)
            .ok_or_else(|| ReadError::Unexpected(format!("<{}> without {name}", self.name)))
    }

    fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find(|child| child.name == name)
    }

    /// Fails on any attribute outside `allowed`, so that markup the writer never writes is
    /// refused rather than half-read.
    fn only(&self, allowed: &[&str]) -> Result<(), ReadError> {
        match self
            .attributes
            .iter()
            .find(|(key, _)| !allowed.contains(&key.as_str()))
        {
            Some((key, _)) => Err(ReadError::Unexpected(format!("<{}> with {key}", self.name))),
            None => Ok(()),
        }
    }
}

/// Reads every page of the package's first document.
///
/// # Errors
///
/// [`ReadError`]: a container, part, element, attribute or image the writer does not make, or a
/// package past `limits`.
pub fn read(bytes: &[u8], limits: &Limits) -> Result<Vec<DisplayList>, ReadError> {
    Ok(read_pages(bytes, limits)?
        .into_iter()
        .map(|page| page.list)
        .collect())
}

/// [`read()`], with each page's glyph runs' text beside its list.
///
/// # Errors
///
/// As [`read()`]'s.
pub fn read_pages(bytes: &[u8], limits: &Limits) -> Result<Vec<ReadPage>, ReadError> {
    let parts: HashMap<String, Vec<u8>> = zip::read(bytes, limits.package_bytes)?
        .into_iter()
        .map(|entry| (format!("/{}", entry.name), entry.data))
        .collect();
    let part = |name: &str| -> Result<Element, ReadError> {
        let data = parts
            .get(name)
            .ok_or_else(|| ReadError::Missing(name.to_owned()))?;
        parse(name, data, limits)
    };
    let root = part(names::ROOT_RELATIONSHIPS)?;
    let sequence_name = root
        .children
        .iter()
        .find(|r| r.attribute("Type") == Some(names::START_PART))
        .and_then(|r| r.attribute("Target"))
        .ok_or_else(|| ReadError::Missing("the StartPart relationship".to_owned()))?
        .to_owned();
    let sequence = part(&sequence_name)?;
    let document_name = sequence
        .child("DocumentReference")
        .and_then(|reference| reference.attribute("Source"))
        .ok_or_else(|| ReadError::Missing("a DocumentReference".to_owned()))?;
    let document_name = resolve(&sequence_name, document_name)?;
    let document = part(&document_name)?;
    let fonts: std::cell::RefCell<HashMap<String, Arc<super::font::ReadFont>>> =
        std::cell::RefCell::default();
    let font = |name: &str| -> Result<Arc<super::font::ReadFont>, ReadError> {
        if let Some(found) = fonts.borrow().get(name) {
            return Ok(Arc::clone(found));
        }
        let font_error = |reason| ReadError::Font {
            part: name.to_owned(),
            reason,
        };
        let mut data = parts
            .get(name)
            .ok_or_else(|| ReadError::Missing(name.to_owned()))?
            .clone();
        // Section 9.1.7.3's consumer step 1 reads the content type; this writer gives every font
        // part the obfuscated type by its extension, and a package that says otherwise is not
        // its own.
        let types = part(names::CONTENT_TYPES)?;
        let obfuscated = types.children.iter().any(|entry| {
            entry.name == "Default"
                && entry.attribute("Extension") == Some(names::FONT_EXTENSION)
                && entry.attribute("ContentType") == Some(names::OBFUSCATED_FONT)
        });
        let guid = super::font::guid_of(name)
            .filter(|_| obfuscated && name.ends_with(names::FONT_EXTENSION))
            .ok_or_else(|| {
                font_error(crate::xps::FontError(
                    "a part name that is not an obfuscated font's",
                ))
            })?;
        // Section 9.1.7.3's consumer step 2c.
        super::font::obfuscate(&mut data, guid);
        let read = Arc::new(super::font::read(&data, limits.elements).map_err(font_error)?);
        fonts
            .borrow_mut()
            .insert(name.to_owned(), Arc::clone(&read));
        Ok(read)
    };
    let profiles = std::cell::RefCell::default();
    let profile = |name: &str| read_profile(&parts, &part, &profiles, name);
    let mut lists = Vec::new();
    let mut sheets = 0_usize;
    for content in &document.children {
        if content.name != "PageContent" {
            return Err(ReadError::Unexpected(content.name.clone()));
        }
        let page_name = resolve(&document_name, content.required("Source")?)?;
        let page = part(&page_name)?;
        let images = |source: &str| -> Result<ReadImage, ReadError> {
            let name = resolve(&page_name, source)?;
            let data = parts
                .get(&name)
                .ok_or_else(|| ReadError::Missing(name.clone()))?;
            if name.ends_with(names::JPEG_ENDING) {
                return read_jpeg(data, limits)
                    .map_err(|reason| ReadError::Image { part: name, reason });
            }
            let (width, height, rgba) = crate::image::decode(data, limits.image_bytes)
                .map_err(|reason| ReadError::Image { part: name, reason })?;
            Ok(ReadImage {
                width,
                height,
                rgba,
                viewbox: (f64::from(width), f64::from(height)),
            })
        };
        let page_fonts = |uri: &str| font(&resolve(&page_name, uri)?);
        let page_profiles = |uri: &str| profile(&resolve(&page_name, uri)?);
        let device_profile = page_ticket(&page_name, &part)?;
        let sheet = sheets;
        sheets = sheets.saturating_add(1);
        for mut read in PageReader::read(&page, &images, &page_fonts, &page_profiles)? {
            read.device_profile.clone_from(&device_profile);
            read.sheet = sheet;
            lists.push(read);
        }
    }
    Ok(lists)
}

/// The part name page `page_name`'s `PrintTicket` gives `PageDeviceColorSpaceProfileURI` under
/// `PageDeviceColorSpaceUsage`'s `MatchToDefault` (`crate::ticket::page`), or `None`
/// where the page relates no ticket, the empty one, or one stating only its paper (ADR 4870). A
/// ticket holding anything else is not this writer's.
fn page_ticket(
    page_name: &str,
    part: &dyn Fn(&str) -> Result<Element, ReadError>,
) -> Result<Option<String>, ReadError> {
    let Some((folder, file)) = page_name.rsplit_once('/') else {
        return Ok(None);
    };
    let relationships = match part(&format!("{folder}/_rels/{file}.rels")) {
        Ok(relationships) => relationships,
        Err(ReadError::Missing(_)) => return Ok(None),
        Err(error) => return Err(error),
    };
    let Some(name) = relationships
        .children
        .iter()
        .find(|relationship| relationship.attribute("Type") == Some(names::PRINT_TICKET))
        .map(|relationship| relationship.required("Target"))
        .transpose()?
    else {
        return Ok(None);
    };
    let ticket = part(name)?;
    if ticket.children.is_empty() {
        // The empty ticket a page that states no setting relates (ADR 4806).
        return Ok(None);
    }
    let unexpected = || ReadError::Unexpected(format!("the page ticket {name}"));
    // A sheet's paper (ADR 4870): `PageMediaSize`, a custom size's two parameters and
    // `PageOrientation`, which name no part and are the writer's to have stated, not the reader's
    // to check.
    let paper = |element: &&Element| {
        (element.name == "psf:Feature"
            && matches!(
                element.attribute("name"),
                Some("psk:PageMediaSize" | "psk:PageOrientation")
            ))
            || (element.name == "psf:ParameterInit"
                && matches!(
                    element.attribute("name"),
                    Some("psk:PageMediaSizeMediaSizeWidth" | "psk:PageMediaSizeMediaSizeHeight")
                ))
    };
    let rest: Vec<&Element> = ticket
        .children
        .iter()
        .filter(|child| !paper(child))
        .collect();
    let [usage, profile] = rest.as_slice() else {
        return if rest.is_empty() {
            Ok(None)
        } else {
            Err(unexpected())
        };
    };
    let matched = usage.name == "psf:Feature"
        && usage.attribute("name") == Some("psk:PageDeviceColorSpaceUsage")
        && matches!(usage.children.as_slice(), [option]
            if option.name == "psf:Option"
                && option.attribute("name") == Some("psk:MatchToDefault"));
    if !matched
        || profile.name != "psf:ParameterInit"
        || profile.attribute("name") != Some("psk:PageDeviceColorSpaceProfileURI")
    {
        return Err(unexpected());
    }
    let [value] = profile.children.as_slice() else {
        return Err(unexpected());
    };
    value.text.clone().map(Some).ok_or_else(unexpected)
}

/// A `ContextColor`'s profile part (ECMA-388 section 15.2; ADR 4619), parsed once a job by the
/// same reader the oracle drew it through, and kept in `cache`. Only a part this writer makes is
/// read: a name ending in the profile extension, which the content types part gives the ICC
/// profile type.
fn read_profile(
    parts: &HashMap<String, Vec<u8>>,
    part: &dyn Fn(&str) -> Result<Element, ReadError>,
    cache: &std::cell::RefCell<HashMap<String, Arc<pdf_colour::icc::Profile>>>,
    name: &str,
) -> Result<Arc<pdf_colour::icc::Profile>, ReadError> {
    if let Some(found) = cache.borrow().get(name) {
        return Ok(Arc::clone(found));
    }
    let types = part(names::CONTENT_TYPES)?;
    let admitted = types.children.iter().any(|entry| {
        entry.name == "Default"
            && entry.attribute("Extension") == Some(super::native::PROFILE_EXTENSION)
            && entry.attribute("ContentType") == Some(super::native::PROFILE_CONTENT_TYPE)
    });
    let suffix = format!(".{}", super::native::PROFILE_EXTENSION);
    if !admitted || !name.ends_with(&suffix) {
        return Err(ReadError::Unexpected(format!(
            "{name}, a colour profile not typed as one"
        )));
    }
    let data = parts
        .get(name)
        .ok_or_else(|| ReadError::Missing(name.to_owned()))?;
    let parsed = Arc::new(pdf_colour::icc::Profile::parse(data).ok_or_else(|| {
        ReadError::Unexpected(format!("{name}, a colour profile that does not parse"))
    })?);
    cache
        .borrow_mut()
        .insert(name.to_owned(), Arc::clone(&parsed));
    Ok(parsed)
}

/// An image part's samples and the extent its `Viewbox` must state (section 13.4.1).
#[derive(Debug)]
struct ReadImage {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    viewbox: (f64, f64),
}

/// A JPEG part a job passed through, read as the writer validated it: its markers by
/// [`crate::jpeg::facts`], which the writer qualified it by, then its samples by `pdf-sandbox`.
fn read_jpeg(data: &[u8], limits: &Limits) -> Result<ReadImage, String> {
    let facts = crate::jpeg::facts(data).map_err(|refused| format!("{refused:?}"))?;
    let bytes = u64::from(facts.width)
        .saturating_mul(u64::from(facts.height))
        .saturating_mul(4);
    if bytes > u64::try_from(limits.image_bytes).unwrap_or(u64::MAX) {
        return Err("an image past the budget".to_owned());
    }
    if !limits.decode_jpeg {
        return Err("a JPEG part, which these limits do not decode".to_owned());
    }
    let (width, height, rgba) = crate::jpeg::decode_confined(data)?;
    if (width, height) != (facts.width, facts.height) {
        return Err("a frame its markers do not state".to_owned());
    }
    Ok(ReadImage {
        width,
        height,
        rgba,
        viewbox: facts.viewbox(),
    })
}

/// The part name a markup reference in the part `from` names, as OPC resolves a relative
/// reference against its source part (RFC 3986 section 5.2, dot segments removed).
///
/// ECMA-388 section 9.1.4 says of a page's image and font references that "They MUST
/// reference these parts by relative URI" (\[M2.82]), as sections 9.1.2 and 9.1.3 say of the
/// document and page references (\[M2.80], \[M2.81]). The standard does not define the term,
/// and RFC 3986 would call `/Documents/1/FixedDocument.fdoc` a relative reference too; Windows'
/// object model reads the clause as a relative-path reference and refuses the other
/// (`XPS_E_ABSOLUTE_REFERENCE`). This reader holds the narrower reading, since its work is to
/// refuse what the consumer the writer prints through refuses (ADR 4549): a reference with a
/// scheme, a network path, an absolute path, or a dot segment above the package's root is
/// [`ReadError::NotRelative`].
fn resolve(from: &str, target: &str) -> Result<String, ReadError> {
    let refused = || ReadError::NotRelative {
        part: from.to_owned(),
        reference: target.to_owned(),
    };
    let scheme = target
        .split_once(':')
        .is_some_and(|(before, _)| !before.contains(['/', '?', '#']));
    if target.is_empty() || target.starts_with('/') || scheme {
        return Err(refused());
    }
    let mut segments: Vec<&str> = from.split('/').skip(1).collect();
    segments.pop();
    for segment in target.split('/') {
        match segment {
            "." => {}
            ".." => {
                segments.pop().ok_or_else(refused)?;
            }
            segment => segments.push(segment),
        }
    }
    Ok(format!("/{}", segments.join("/")))
}

/// The part as a tree, refusing a document past the limits.
fn parse(name: &str, data: &[u8], limits: &Limits) -> Result<Element, ReadError> {
    let xml_error = |reason: String| ReadError::Xml {
        part: name.to_owned(),
        reason,
    };
    let text = std::str::from_utf8(data).map_err(|error| xml_error(error.to_string()))?;
    let mut stack: Vec<Element> = vec![Element::default()];
    let mut count = 0_usize;
    for token in xmlparser::Tokenizer::from(text) {
        let token = token.map_err(|error| xml_error(error.to_string()))?;
        match token {
            xmlparser::Token::ElementStart { prefix, local, .. } => {
                count = count.saturating_add(1);
                if count > limits.elements || stack.len() > limits.depth {
                    return Err(ReadError::PastLimits(name.to_owned()));
                }
                let name = if prefix.is_empty() {
                    local.as_str().to_owned()
                } else {
                    format!("{}:{}", prefix.as_str(), local.as_str())
                };
                stack.push(Element {
                    name,
                    ..Element::default()
                });
            }
            xmlparser::Token::Attribute {
                prefix,
                local,
                value,
                ..
            } => {
                let value = markup::unescape(value.as_str())
                    .ok_or_else(|| xml_error("an entity reference".to_owned()))?;
                let key = if prefix.is_empty() {
                    local.as_str().to_owned()
                } else {
                    format!("{}:{}", prefix.as_str(), local.as_str())
                };
                if let Some(element) = stack.last_mut() {
                    element.attributes.push((key, value));
                }
            }
            xmlparser::Token::ElementEnd { end, .. } => {
                if matches!(end, xmlparser::ElementEnd::Open) {
                    continue;
                }
                let element = stack
                    .pop()
                    .filter(|_| !stack.is_empty())
                    .ok_or_else(|| xml_error("an unbalanced end tag".to_owned()))?;
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(element);
                }
            }
            xmlparser::Token::Text { text } if text.as_str().trim().is_empty() => {}
            xmlparser::Token::Text { text } => match stack.last_mut() {
                Some(element) if element.name == "psf:Value" && element.text.is_none() => {
                    element.text = Some(
                        markup::unescape(text.as_str())
                            .ok_or_else(|| xml_error("an entity reference".to_owned()))?,
                    );
                }
                _ => return Err(xml_error("content the writer never writes".to_owned())),
            },
            xmlparser::Token::Declaration { .. } => {}
            _ => return Err(xml_error("content the writer never writes".to_owned())),
        }
    }
    let mut document = stack
        .pop()
        .filter(|_| stack.is_empty())
        .ok_or_else(|| xml_error("an unclosed element".to_owned()))?;
    match document.children.len() {
        1 => Ok(document.children.remove(0)),
        _ => Err(xml_error("not one root element".to_owned())),
    }
}

/// Decodes an image part by its `ImageSource`.
type Images<'a> = dyn Fn(&str) -> Result<ReadImage, ReadError> + 'a;

/// Reads a font part by a run's `FontUri`.
type Fonts<'a> = dyn Fn(&str) -> Result<Arc<super::font::ReadFont>, ReadError> + 'a;

/// Reads a profile part by a `ContextColor`'s profile URI.
type Profiles<'a> = dyn Fn(&str) -> Result<Arc<pdf_colour::icc::Profile>, ReadError> + 'a;

struct PageReader<'a> {
    list: DisplayList,
    resources: HashMap<String, (FillRule, Arc<Path>)>,
    images: &'a Images<'a>,
    fonts: &'a Fonts<'a>,
    profiles: &'a Profiles<'a>,
    glyphs: Vec<ReadGlyph>,
    /// The enclosing canvases' `RenderTransform`s and brushes, composed: an element's own space
    /// into the list's. The identity outside a tiled brush (ADR 4981).
    space: Transform,
}

impl<'a> PageReader<'a> {
    fn read(
        page: &Element,
        images: &'a Images<'a>,
        fonts: &'a Fonts<'a>,
        profiles: &'a Profiles<'a>,
    ) -> Result<Vec<ReadPage>, ReadError> {
        if page.name != "FixedPage" {
            return Err(ReadError::Unexpected(page.name.clone()));
        }
        let points = |name: &str| -> Result<f32, ReadError> {
            let stated = page.required(name)?;
            // The value's text is carried, and it is all `ParseFloatError` knows: empty, or not
            // a number's spelling.
            let units: f64 = stated
                .parse()
                .map_err(|_| markup::syntax("a page size", stated))?;
            // The writer stated the list's `f32` times 4/3 in `f64`; the quotient rounds back.
            #[expect(
                clippy::cast_possible_truncation,
                reason = "the writer's own f32, scaled and scaled back"
            )]
            let points = (units / names::UNITS_PER_POINT) as f32;
            Ok(points)
        };
        let mut reader = PageReader {
            list: DisplayList::new(Size::new(points("Width")?, points("Height")?)),
            resources: HashMap::new(),
            images,
            fonts,
            profiles,
            glyphs: Vec::new(),
            space: Transform::IDENTITY,
        };
        let mut roots = Vec::new();
        for child in &page.children {
            match child.name.as_str() {
                "FixedPage.Resources" if roots.is_empty() => reader.resources(child)?,
                "Canvas" => roots.push(child),
                _ => return Err(ReadError::Unexpected(child.name.clone())),
            }
        }
        if roots.is_empty() {
            return Err(ReadError::Missing("the page's root canvas".to_owned()));
        }
        let sheet = reader.list.page_size;
        let height = f64::from(sheet.height) * names::UNITS_PER_POINT;
        let mut pages = Vec::new();
        for root in roots {
            root.only(&["RenderTransform"])?;
            let text = root.required("RenderTransform")?;
            // The value's text is carried, which says everything the float parser's refusal does.
            let stated: Vec<f64> = text
                .split(',')
                .map(str::parse::<f64>)
                .collect::<Result<_, _>>()
                .map_err(|_| markup::syntax("the root transform", text))?;
            // The page's flip into page units, scaled by the page's own scale and moved to its
            // place on the sheet (ADR 4869): `a,0,0,-a,left,top` with `a` above zero.
            let [scale, 0.0, 0.0, flipped, left, top] = stated[..] else {
                return Err(ReadError::Unexpected(
                    "a root canvas that is not a page's flip into page units".to_owned(),
                ));
            };
            let close = |stated: f64, expected: f64| {
                (stated - expected).abs() <= 1e-6 * expected.abs().max(1.0)
            };
            if !(scale.is_finite()
                && scale > 0.0
                && close(flipped, -scale)
                && left.is_finite()
                && top.is_finite())
            {
                return Err(ReadError::Unexpected(
                    "a root canvas that is not a page's flip into page units".to_owned(),
                ));
            }
            let own =
                close(scale, names::UNITS_PER_POINT) && close(left, 0.0) && close(top, height);
            // A page at its own size on its own sheet is the sheet's size; a placed one holds what
            // of the sheet lies above and to the right of its own origin, in its own units.
            #[expect(
                clippy::cast_possible_truncation,
                reason = "the writer's own f32 sizes, scaled and scaled back"
            )]
            let (size, on_sheet) = if own {
                (sheet, Transform::IDENTITY)
            } else {
                let width = f64::from(sheet.width) * names::UNITS_PER_POINT;
                let cell_scale = (scale / names::UNITS_PER_POINT) as f32;
                let dx = (left / names::UNITS_PER_POINT) as f32;
                let dy = ((height - top) / names::UNITS_PER_POINT) as f32;
                (
                    Size::new(((width - left) / scale) as f32, (top / scale) as f32),
                    Transform::new(cell_scale, 0.0, 0.0, cell_scale, dx, dy),
                )
            };
            reader.list = DisplayList::new(size);
            reader.glyphs = Vec::new();
            let commands = reader.root(root)?;
            for command in commands {
                reader.list.push(command);
            }
            pages.push(ReadPage {
                list: std::mem::replace(&mut reader.list, DisplayList::new(sheet)),
                glyphs: std::mem::take(&mut reader.glyphs),
                device_profile: None,
                sheet: 0,
                sheet_size: sheet,
                on_sheet,
            });
        }
        Ok(pages)
    }

    fn resources(&mut self, element: &Element) -> Result<(), ReadError> {
        let dictionary = element
            .child("ResourceDictionary")
            .ok_or_else(|| ReadError::Unexpected("resources without a dictionary".to_owned()))?;
        for geometry in &dictionary.children {
            if geometry.name != "PathGeometry" {
                return Err(ReadError::Unexpected(geometry.name.clone()));
            }
            geometry.only(&["x:Key", "FillRule", "Figures"])?;
            let rule = markup::parse_fill_rule(geometry.required("FillRule")?)?;
            let (_, path) = parse_path_data(geometry.required("Figures")?)?;
            let key = geometry.required("x:Key")?.to_owned();
            // A key names one resource of its dictionary, so the writer stating one twice is a
            // fault to say and not a last word to take.
            if self
                .resources
                .insert(key.clone(), (rule, Arc::new(path)))
                .is_some()
            {
                return Err(ReadError::Unexpected(format!("a second resource {key}")));
            }
        }
        Ok(())
    }

    /// The root canvas: its content clip, then the page's commands.
    fn root(&mut self, root: &Element) -> Result<Vec<Command>, ReadError> {
        let mut children = root.children.iter().peekable();
        if let Some(clip) = children.next_if(|child| child.name == "Canvas.Clip") {
            let geometry = clip
                .child("PathGeometry")
                .ok_or_else(|| ReadError::Unexpected("a clip without geometry".to_owned()))?;
            let (_, path) = parse_path_data(geometry.required("Figures")?)?;
            let hull = path
                .hull()
                .ok_or_else(|| ReadError::Unexpected("an empty content clip".to_owned()))?;
            self.list
                .set_content_clip(Rect::from_corners(hull.min, hull.max));
        }
        let rest: Vec<&Element> = children.collect();
        self.scope(&rest, None)
    }

    /// The commands of one scope — the page, a group's elements or a mask's — under the clip
    /// chain `clip` the scope's own canvases have opened.
    fn scope(
        &mut self,
        elements: &[&Element],
        clip: Option<ClipId>,
    ) -> Result<Vec<Command>, ReadError> {
        let mut commands = Vec::new();
        for element in elements {
            self.element(element, clip, &mut commands)?;
        }
        Ok(commands)
    }

    fn element(
        &mut self,
        element: &Element,
        clip: Option<ClipId>,
        out: &mut Vec<Command>,
    ) -> Result<(), ReadError> {
        match element.name.as_str() {
            "Path" if tiled_brush(element).is_some() => self.tiled(element, clip, out)?,
            "Path" if tiled_stroke_brush(element).is_some() => {
                self.tiled_stroke(element, clip, out)?;
            }
            "Path" => out.push(self.path(element, clip, None)?),
            "Glyphs" => self.glyph_run(element, clip, out)?,
            // A copy of a tiled brush's cell (ADR 4981): its elements in the space it moves them to.
            "Canvas" if element.attribute("RenderTransform").is_some() => {
                element.only(&["RenderTransform"])?;
                let outer = self.space;
                self.space = super::tiles::then_wide(
                    parse_matrix(element.required("RenderTransform")?)?,
                    outer,
                );
                let mut read = Ok(());
                for child in &element.children {
                    read = self.element(child, clip, out);
                    if read.is_err() {
                        break;
                    }
                }
                self.space = outer;
                read?;
            }
            "Canvas" if element.attribute("Opacity").is_some() => {
                element.only(&["Opacity"])?;
                let alpha = number(element.required("Opacity")?)?;
                let (mask, rest) = self.split_mask(element)?;
                let commands = self.scope(&rest, None)?;
                out.push(Command::Group {
                    commands,
                    alpha,
                    clip,
                    mask,
                    blend: BlendMode::Normal,
                    isolated: true,
                    knockout: false,
                    alpha_is_shape: false,
                    blending: None,
                });
            }
            "Canvas" => {
                element.only(&[])?;
                if let Some(geometry) = element.child("Canvas.Clip") {
                    let clip = self.clip(geometry, clip)?;
                    let rest: Vec<&Element> = element
                        .children
                        .iter()
                        .filter(|child| child.name != "Canvas.Clip")
                        .collect();
                    for child in rest {
                        self.element(child, Some(clip), out)?;
                    }
                } else {
                    let (mask, rest) = self.split_mask(element)?;
                    let (Some(mask), [path]) = (mask, rest.as_slice()) else {
                        return Err(ReadError::Unexpected(
                            "a canvas that is neither a clip, a group nor a mask".to_owned(),
                        ));
                    };
                    if tiled_brush(path).is_some() {
                        // ADR 5095: a tiled stroke of mixed mitres, its outline the mask over a
                        // cover the brush fills — the tiles in one group the mask shapes, as the
                        // interpretation draws a tiled stroke (§11.5.2).
                        let mut tiles = Vec::new();
                        self.tiled(path, None, &mut tiles)?;
                        out.push(Command::Group {
                            commands: tiles,
                            alpha: 1.0,
                            clip,
                            mask: Some(mask),
                            blend: BlendMode::Normal,
                            isolated: true,
                            knockout: false,
                            alpha_is_shape: false,
                            blending: None,
                        });
                    } else {
                        out.push(self.path(path, clip, Some(mask))?);
                    }
                }
            }
            other => return Err(ReadError::Unexpected(other.to_owned())),
        }
        Ok(())
    }

    /// A `<Glyphs>` run back into one fill per glyph, by the construction `runs` states: each
    /// glyph's outline from the font part, its transform the run's `RenderTransform` times the em
    /// size with y flipped back, moved along the baseline by the advances before it.
    fn glyph_run(
        &mut self,
        element: &Element,
        clip: Option<ClipId>,
        out: &mut Vec<Command>,
    ) -> Result<(), ReadError> {
        element.only(&[
            "FontUri",
            "FontRenderingEmSize",
            "OriginX",
            "OriginY",
            "RenderTransform",
            "Fill",
            "Opacity",
            "UnicodeString",
            "Indices",
        ])?;
        if element.required("OriginX")? != "0" || element.required("OriginY")? != "0" {
            return Err(ReadError::Unexpected(
                "a run whose origin is not its transform's".to_owned(),
            ));
        }
        let font = (self.fonts)(element.required("FontUri")?)?;
        let em_text = element.required("FontRenderingEmSize")?;
        // The value's text is carried, which says everything the float parser's refusal does.
        let em: f64 = em_text
            .parse()
            .map_err(|_| markup::syntax("an em size", em_text))?;
        if !em.is_normal() || em < 0.0 {
            return Err(ReadError::Syntax(markup::syntax(
                "an em size",
                "FontRenderingEmSize",
            )));
        }
        let render = parse_matrix(element.required("RenderTransform")?)?.then(self.space);
        let opacity = element.attribute("Opacity").map_or(Ok(1.0), number)?;
        let fill = self.run_fill(element, opacity)?;
        let unicode: Vec<u16> = element
            .attribute("UnicodeString")
            .map_or("", |text| text.strip_prefix("{}").unwrap_or(text))
            .encode_utf16()
            .collect();
        let has_text = element.attribute("UnicodeString").is_some();
        let mut along = 0.0_f64;
        let mut units = unicode.iter();
        let mut left_in_cluster = 0_usize;
        for (index, entry) in element.required("Indices")?.split(';').enumerate() {
            let bad = || ReadError::Syntax(markup::syntax("a glyph index", entry));
            let (cluster, glyph, advance) = glyph_mapping(entry).ok_or_else(bad)?;
            if cluster.is_some() && left_in_cluster > 0 {
                return Err(bad());
            }
            let outline = font.outlines.get(glyph).ok_or_else(bad)?;
            // The cluster this glyph opens, or the one it continues.
            let mut text = String::new();
            if left_in_cluster == 0 {
                let (code_units, glyphs) = cluster.unwrap_or((1, 1));
                if has_text {
                    let taken: Vec<u16> = units.by_ref().take(code_units).copied().collect();
                    if taken.len() != code_units {
                        return Err(bad());
                    }
                    // `FromUtf16Error` holds nothing; the entry `bad` carries is the cause.
                    text = String::from_utf16(&taken).map_err(|_| bad())?;
                }
                left_in_cluster = glyphs;
            } else if cluster.is_some() {
                return Err(bad());
            }
            left_in_cluster = left_in_cluster.saturating_sub(1);
            let transform = glyph_transform(render, em, along);
            let centre = centre_of(outline, transform);
            self.glyphs.push(ReadGlyph { text, centre });
            if !outline.commands().is_empty() {
                let outline = Arc::clone(outline);
                self.paint_glyph(&fill, (outline, transform), clip, out)?;
            }
            if !advance.is_empty() {
                // The entry `bad` carries holds the advance's text, all the parser's refusal knows.
                let step: f64 = advance.parse().map_err(|_| bad())?;
                if !step.is_finite() || step < 0.0 {
                    return Err(bad());
                }
                along += step / 100.0;
            }
            if index >= markup::MOST_POINTS {
                return Err(ReadError::PastLimits("a glyph run".to_owned()));
            }
        }
        if left_in_cluster > 0 || units.next().is_some() {
            return Err(ReadError::Unexpected(
                "a run whose clusters do not cover its text".to_owned(),
            ));
        }
        Ok(())
    }

    /// What fills a run's glyphs: [`Self::run_paint`]'s colour or nothing, or, for ADR 5030's probe,
    /// a tiled `VisualBrush` in `Glyphs.Fill` with the run's own `RenderTransform`, which states no
    /// `Fill` and no opacity beside it.
    fn run_fill<'e>(&self, element: &'e Element, opacity: f32) -> Result<RunFill<'e>, ReadError> {
        let Some(brush) = tiled_run_brush(element) else {
            return Ok(match self.run_paint(element, opacity)? {
                Some(paint) => RunFill::Paint(paint),
                None => RunFill::Nothing,
            });
        };
        if element.attribute("Fill").is_some() || opacity < 1.0 {
            return Err(ReadError::Unexpected(
                "a run filled with a tiled brush and stating a colour or an opacity".to_owned(),
            ));
        }
        let render = parse_matrix(element.required("RenderTransform")?)?;
        Ok(RunFill::Tiled(brush, render))
    }

    /// One glyph's outline under `transform` painted as `fill` says: a fill of its colour, or the
    /// region the tiled brush fills (ADR 5030).
    fn paint_glyph(
        &mut self,
        fill: &RunFill<'_>,
        (outline, transform): (Arc<Path>, Transform),
        clip: Option<ClipId>,
        out: &mut Vec<Command>,
    ) -> Result<(), ReadError> {
        match fill {
            RunFill::Nothing => {}
            RunFill::Paint(paint) => out.push(Command::Fill {
                path: outline,
                transform,
                fill_rule: FillRule::NonZero,
                paint: paint.clone(),
                clip,
                mask: None,
                blend: BlendMode::Normal,
            }),
            RunFill::Tiled(brush, render) => {
                self.fill_tiled(
                    brush,
                    *render,
                    Area::Fill(&outline, transform, FillRule::NonZero),
                    clip,
                    out,
                )?;
            }
        }
        Ok(())
    }

    /// A run's paint as its markup states it: a colour in the `Fill` attribute, or none where the
    /// run states its text alone and its glyphs are painted by the paths written beside it, since
    /// section 12.1 gives a run with no `Fill` "no visible effect" (ADR 4877). The writer's trace
    /// run is a colour like any other (ADR 4898).
    fn run_paint(&self, element: &Element, opacity: f32) -> Result<Option<Paint>, ReadError> {
        if element.child("Glyphs.Fill").is_some() {
            return Err(ReadError::Unexpected(
                "a run filled with a brush other than a tiled one, which the writer paints as paths"
                    .to_owned(),
            ));
        }
        element
            .attribute("Fill")
            .map(|colour| Ok(Paint::Solid(self.colour(colour, opacity)?)))
            .transpose()
    }

    fn split_mask<'e>(
        &mut self,
        element: &'e Element,
    ) -> Result<(Option<SoftMaskId>, Vec<&'e Element>), ReadError> {
        let rest: Vec<&Element> = element
            .children
            .iter()
            .filter(|child| child.name != "Canvas.OpacityMask")
            .collect();
        let Some(mask) = element.child("Canvas.OpacityMask") else {
            return Ok((None, rest));
        };
        if let Some(brush) = mask.child("ImageBrush") {
            let commands = vec![self.mask_image(brush)?];
            let id = self
                .list
                .add_soft_mask(SoftMask {
                    commands,
                    kind: SoftMaskKind::Alpha,
                    transfer: None,
                    luminance: None,
                    black: None,
                })
                .map_err(ReadError::Table)?;
            return Ok((Some(id), rest));
        }
        let visual = mask
            .child("VisualBrush")
            .and_then(|brush| brush.child("VisualBrush.Visual"))
            .and_then(|visual| visual.child("Canvas"))
            .ok_or_else(|| ReadError::Unexpected("a mask that is not a visual brush".to_owned()))?;
        let inner: Vec<&Element> = visual.children.iter().collect();
        let commands = self.scope(&inner, None)?;
        let id = self
            .list
            .add_soft_mask(SoftMask {
                commands,
                kind: SoftMaskKind::Alpha,
                transfer: None,
                luminance: None,
                black: None,
            })
            .map_err(ReadError::Table)?;
        Ok((Some(id), rest))
    }

    /// The writer's raster mask (ADR 4927): an `ImageBrush` over the unit square whose `Transform`
    /// places it, read as an alpha mask of one image, section 13.8's alpha being the image's.
    ///
    /// The brush's viewport has its first row at the top and a list image's unit square at the
    /// bottom (§8.9.4), so the image's transform is the brush's after a flip of the unit square.
    fn mask_image(&self, brush: &Element) -> Result<Command, ReadError> {
        brush.only(&[
            "ImageSource",
            "Viewbox",
            "ViewboxUnits",
            "Viewport",
            "ViewportUnits",
            "TileMode",
            "Transform",
        ])?;
        let ReadImage {
            width,
            height,
            rgba: data,
            viewbox,
        } = (self.images)(brush.required("ImageSource")?)?;
        if brush.required("Viewbox")? != format!("0,0,{},{}", viewbox.0, viewbox.1)
            || brush.required("Viewport")? != "0,0,1,1"
            || brush.required("ViewboxUnits")? != "Absolute"
            || brush.required("ViewportUnits")? != "Absolute"
            || brush.required("TileMode")? != "None"
        {
            return Err(ReadError::Unexpected(
                "a mask's image brush not over the unit square".to_owned(),
            ));
        }
        let placement = parse_matrix(brush.required("Transform")?)?.then(self.space);
        Ok(Command::Image {
            image: ImageSource::Decoded(Image {
                width,
                height,
                data: data.into(),
                interpolate: true,
                sample_alpha: SampleAlpha::Opacity,
                layout: pdf_render::SampleLayout::Rgba,
            }),
            transform: Transform::new(1.0, 0.0, 0.0, -1.0, 0.0, 1.0).then(placement),
            alpha: 1.0,
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        })
    }

    fn clip(&mut self, element: &Element, parent: Option<ClipId>) -> Result<ClipId, ReadError> {
        let geometry = element
            .child("PathGeometry")
            .ok_or_else(|| ReadError::Unexpected("a clip without geometry".to_owned()))?;
        geometry.only(&["FillRule", "Transform", "Figures"])?;
        let (_, path) = parse_path_data(geometry.required("Figures")?)?;
        self.list
            .add_clip(Clip {
                path,
                // ECMA-388 section 11.2.1.1's `Transform` is optional, and without it no matrix is
                // applied; the writer states none, its figures already placed (ADR 5083).
                transform: geometry
                    .attribute("Transform")
                    .map_or(Ok(Transform::IDENTITY), parse_matrix)?
                    .then(self.space),
                fill_rule: markup::parse_fill_rule(geometry.required("FillRule")?)?,
                parent,
            })
            .map_err(ReadError::Table)
    }

    /// A `<Path>`: a fill, a stroke, or an image over the unit square.
    /// A `Fill` or `Stroke` colour: the writer's `#FFRRGGBB`, or section 15.2's `ContextColor`
    /// under a profile part, converted as the oracle converted it (ADR 4618 point 4) — by the
    /// profile's colorimetric transform with the compensation the oracle applies by default, onto
    /// the device's components, which are the only conditions a colour is marked under.
    fn colour(&self, text: &str, opacity: f32) -> Result<Color, ReadError> {
        let Some(context) = text.strip_prefix("ContextColor ") else {
            return Ok(parse_colour(text, opacity)?);
        };
        let (uri, values) = context
            .split_once(' ')
            .ok_or_else(|| markup::syntax("a context colour", text))?;
        let values =
            markup::numbers(values).ok_or_else(|| markup::syntax("a context colour", text))?;
        let profile = (self.profiles)(uri)?;
        let Some((alpha, channels)) = values.split_first() else {
            return Err(ReadError::Syntax(markup::syntax("a context colour", text)));
        };
        // [M8.17]: "The context color MUST specify the matching number of channel float values".
        if channels.len() != profile.channels() {
            return Err(ReadError::Syntax(markup::syntax("a context colour", text)));
        }
        // [M8.16]: alpha and channel values "MUST be clamped to the valid range from 0.0 to 1.0
        // before any further processing".
        let channels: Vec<f32> = channels.iter().map(|value| value.clamp(0.0, 1.0)).collect();
        let converted = pdf_colour::colour::Conversion::new(
            pdf_colour::colour::Compositing::Device,
            pdf_colour::icc::Rendering::compensating(),
        )
        .paint(&pdf_colour::colour::ColourSpace::Icc { profile }, &channels);
        Ok(Color {
            a: alpha.clamp(0.0, 1.0) * opacity,
            ..converted
        })
    }

    fn path(
        &self,
        element: &Element,
        clip: Option<ClipId>,
        mask: Option<SoftMaskId>,
    ) -> Result<Command, ReadError> {
        if element.name != "Path" {
            return Err(ReadError::Unexpected(element.name.clone()));
        }
        let alpha = element.attribute("Opacity").map_or(Ok(1.0), number)?;
        let transform = element
            .attribute("RenderTransform")
            .map_or(Ok(Transform::IDENTITY), parse_matrix)?
            .then(self.space);
        let (rule, path) = self.data(element.required("Data")?)?;
        if let Some(fill) = element.attribute("Fill") {
            element.only(&["Data", "Fill", "Opacity", "RenderTransform"])?;
            return Ok(Command::Fill {
                path,
                transform,
                fill_rule: rule.unwrap_or(FillRule::EvenOdd),
                paint: Paint::Solid(self.colour(fill, alpha)?),
                clip,
                mask,
                blend: BlendMode::Normal,
            });
        }
        if let Some(colour) = element.attribute("Stroke") {
            return Ok(Command::Stroke {
                path,
                transform,
                stroke: pen(element)?,
                paint: Paint::Solid(self.colour(colour, alpha)?),
                clip,
                mask,
                blend: BlendMode::Normal,
            });
        }
        element.only(&["Data", "Opacity", "RenderTransform"])?;
        let fill = element
            .child("Path.Fill")
            .ok_or_else(|| ReadError::Unexpected("a path with no brush".to_owned()))?;
        if let Some(shading) = gradient(fill, transform, alpha)? {
            return Ok(Command::Fill {
                path,
                transform,
                fill_rule: rule.unwrap_or(FillRule::EvenOdd),
                paint: Paint::Shading(Arc::new(shading)),
                clip,
                mask,
                blend: BlendMode::Normal,
            });
        }
        if let Some(shading) = self.mesh(fill, transform, alpha)? {
            return Ok(Command::Fill {
                path,
                transform,
                fill_rule: rule.unwrap_or(FillRule::EvenOdd),
                paint: Paint::Shading(Arc::new(shading)),
                clip,
                mask,
                blend: BlendMode::Normal,
            });
        }
        let brush = fill
            .child("ImageBrush")
            .ok_or_else(|| ReadError::Unexpected("a path with no brush".to_owned()))?;
        let ReadImage {
            width,
            height,
            rgba: data,
            viewbox,
        } = (self.images)(brush.required("ImageSource")?)?;
        if brush.required("Viewbox")? != format!("0,0,{},{}", viewbox.0, viewbox.1) {
            return Err(ReadError::Unexpected(
                "a viewbox not the image's own".to_owned(),
            ));
        }
        let opaque = data
            .as_chunks::<4>()
            .0
            .iter()
            .all(|sample| sample[3] == 255);
        Ok(Command::Image {
            image: ImageSource::Decoded(Image {
                width,
                height,
                data: data.into(),
                // `crate::image::decode` reads every colour type the writer uses as four bytes.
                layout: pdf_render::SampleLayout::Rgba,
                interpolate: true,
                sample_alpha: if opaque {
                    SampleAlpha::Shape
                } else {
                    SampleAlpha::Opacity
                },
            }),
            transform,
            alpha,
            clip,
            mask,
            blend: BlendMode::Normal,
        })
    }

    /// A `<Path>` filled with a tiled `VisualBrush` (ADR 4981) as section 13.4.2.2's `Tile` paints
    /// it: the region the path's geometry encloses is a clip, and every tile that region reaches
    /// is the brush's visual moved by whole viewports, clipped to its viewport — the temporary
    /// canvas section 18.7.4 renders each tile to — placed precisely, as section 18.7.3 requires.
    fn tiled(
        &mut self,
        element: &Element,
        clip: Option<ClipId>,
        out: &mut Vec<Command>,
    ) -> Result<(), ReadError> {
        element.only(&["Data", "RenderTransform"])?;
        let render = element
            .attribute("RenderTransform")
            .map_or(Ok(Transform::IDENTITY), parse_matrix)?;
        let to_list = render.then(self.space);
        let (rule, path) = self.data(element.required("Data")?)?;
        let brush = tiled_brush(element)
            .ok_or_else(|| ReadError::Unexpected("a tiled brush's brush".to_owned()))?;
        let region = Area::Fill(path.as_ref(), to_list, rule.unwrap_or(FillRule::EvenOdd));
        self.fill_tiled(brush, render, region, clip, out)
    }

    /// A `<Path>` whose `Path.Stroke` is a tiled `VisualBrush` (ADR 5045): section 11.1.3's
    /// borders the stroke properties deposit, filled with the brush — the tiles shaped by an alpha
    /// mask of the stroke, as §11.5.2 states a stroke's shape and the interpretation draws one.
    fn tiled_stroke(
        &mut self,
        element: &Element,
        clip: Option<ClipId>,
        out: &mut Vec<Command>,
    ) -> Result<(), ReadError> {
        let stroke = pen(element)?;
        if element.attribute("Stroke").is_some() || element.attribute("Opacity").is_some() {
            return Err(ReadError::Unexpected(
                "a tiled stroke's colour or opacity".to_owned(),
            ));
        }
        let render = element
            .attribute("RenderTransform")
            .map_or(Ok(Transform::IDENTITY), parse_matrix)?;
        let to_list = render.then(self.space);
        let (_, path) = self.data(element.required("Data")?)?;
        let brush = tiled_stroke_brush(element)
            .ok_or_else(|| ReadError::Unexpected("a tiled stroke's brush".to_owned()))?;
        self.fill_tiled(
            brush,
            render,
            Area::Stroke(path.as_ref(), to_list, &stroke),
            clip,
            out,
        )
    }

    /// The `area` filled with the tiled `brush` of an element whose `RenderTransform` is `render`:
    /// a `<Path>`'s region is its geometry or its stroke, and a `<Glyphs>` run's each of its
    /// glyphs' outlines (ADR 5030).
    fn fill_tiled(
        &mut self,
        brush: &Element,
        render: Transform,
        area: Area<'_>,
        clip: Option<ClipId>,
        out: &mut Vec<Command>,
    ) -> Result<(), ReadError> {
        let unexpected = |what: &str| ReadError::Unexpected(format!("a tiled brush's {what}"));
        brush.only(&[
            "Viewbox",
            "ViewboxUnits",
            "Viewport",
            "ViewportUnits",
            "TileMode",
            "Transform",
        ])?;
        let viewbox = brush.required("Viewbox")?;
        if viewbox != brush.required("Viewport")?
            || brush.required("ViewboxUnits")? != "Absolute"
            || brush.required("ViewportUnits")? != "Absolute"
        {
            return Err(unexpected("box"));
        }
        let [x, y, width, height] = match viewbox
            .split(',')
            .map(number)
            .collect::<Result<Vec<f32>, _>>()?
            .as_slice()
        {
            [x, y, width, height] if width.is_normal() && height.is_normal() => {
                [*x, *y, width.abs(), height.abs()]
            }
            _ => return Err(unexpected("viewbox")),
        };
        let brush_to_list = super::tiles::then_wide(
            brush
                .attribute("Transform")
                .map_or(Ok(Transform::IDENTITY), parse_matrix)?,
            super::tiles::then_wide(render, self.space),
        );
        let into_brush =
            super::tiles::invert_wide(brush_to_list).ok_or_else(|| unexpected("transform"))?;
        let canvas = match brush
            .child("VisualBrush.Visual")
            .map(|visual| visual.children.as_slice())
        {
            Some([canvas]) if canvas.name == "Canvas" && canvas.attributes.is_empty() => canvas,
            _ => return Err(unexpected("visual")),
        };
        // What cuts the tiles: a fill's region is a clip; a stroke's tiles stay inside `clip` and
        // are shaped by the stroke afterwards.
        let (region, hull) = match area {
            Area::Fill(path, to_list, rule) => {
                let region = self
                    .list
                    .add_clip(Clip {
                        path: path.clone(),
                        transform: to_list,
                        fill_rule: rule,
                        parent: clip,
                    })
                    .map_err(ReadError::Table)?;
                (Some(region), path.hull().map(|hull| hull.mapped(to_list)))
            }
            Area::Stroke(path, to_list, stroke) => {
                (clip, pdf_render::stroked_bounds(path, stroke, to_list))
            }
        };
        // The tiles the region reaches: its hull in the list's space, carried into the brush's.
        let Some(hull) = hull else {
            return Ok(());
        };
        let reach = hull.mapped(into_brush);
        // The interpretation's span (`pdf-model`'s `lattice::span`, ADR 0169): every tile whose
        // box comes within a step of the hull, one more on each side than the hull's own cells.
        // A stroke's tiles are shaped after they are drawn, so a tile the stroke's geometry does
        // not reach still inks the anti-aliased pixels its shape's edge shares with it, as the
        // oracle's does (ADR 5063); `last` is past the end.
        let span = |low: f32, high: f32, origin: f32, size: f32| {
            let first = ((low - origin - size) / size).floor();
            let last = ((high - origin) / size).ceil() + 1.0;
            (first.is_finite() && last.is_finite() && last - first <= MOST_TILES_ACROSS)
                .then_some((first, last))
        };
        let (Some(columns), Some(rows)) = (
            span(reach.min.x, reach.max.x, x, width),
            span(reach.min.y, reach.max.y, y, height),
        ) else {
            return Err(unexpected("extent"));
        };
        // A viewport that cuts nothing is not stated, as the oracle states no `/BBox` that cuts
        // nothing (`unclip_redundant`): an anti-aliased clip keeps only a fraction of a boundary
        // pixel a mark lies on, where the geometry states the whole of it.
        let viewport = Rect::from_corners(Point::new(x, y), Point::new(x + width, y + height));
        let cuts = self.viewport_cuts(canvas, viewport)?;
        // ADR 5063: the tiles a fill's interior reaches, by the scan the interpretation cut its
        // lattice with, over the viewport, the cell box a tile is drawn inside. A tile the hull reaches and the
        // interior does not still lies in the anti-aliased boundary pixels of the region's clip,
        // where its coverage times the clip's is ink the geometry does not state, and the oracle
        // never drew it.
        let reach = reach_of(&area, into_brush, (width, height), viewport);
        let outer = self.space;
        let mut shaped = Vec::new();
        let read = self.tiles_over(
            (canvas, [x, y, width, height], brush_to_list),
            ((columns, rows), reach.as_ref()),
            (region, cuts),
            if matches!(area, Area::Stroke(..)) {
                &mut shaped
            } else {
                out
            },
        );
        self.space = outer;
        read?;
        if let Area::Stroke(path, to_list, stroke) = area {
            self.shaped(shaped, (path, to_list, stroke), out)?;
        }
        Ok(())
    }

    /// A tiled stroke's tiles `shaped` as the interpretation states a stroke's region: one
    /// isolated group under an alpha mask whose one command is the stroke in opaque white (ADR
    /// 5045, §11.5.2).
    fn shaped(
        &mut self,
        shaped: Vec<Command>,
        (path, to_list, stroke): (&Path, Transform, &Stroke),
        out: &mut Vec<Command>,
    ) -> Result<(), ReadError> {
        let shape = self
            .list
            .add_soft_mask(SoftMask {
                commands: vec![Command::Stroke {
                    path: Arc::new(path.clone()),
                    transform: to_list,
                    stroke: stroke.clone(),
                    paint: Paint::Solid(Color::WHITE),
                    clip: None,
                    mask: None,
                    blend: BlendMode::Normal,
                }],
                kind: SoftMaskKind::Alpha,
                transfer: None,
                luminance: None,
                black: None,
            })
            .map_err(ReadError::Table)?;
        out.push(Command::Group {
            commands: shaped,
            alpha: 1.0,
            clip: None,
            mask: Some(shape),
            blend: BlendMode::Normal,
            isolated: true,
            knockout: false,
            alpha_is_shape: false,
            blending: None,
        });
        Ok(())
    }

    /// Whether `viewport` cuts any of what `canvas` draws, in the brush's own space: a mark it
    /// cannot bound counts as cut.
    fn viewport_cuts(&mut self, canvas: &Element, viewport: Rect) -> Result<bool, ReadError> {
        let outer = self.space;
        self.space = Transform::IDENTITY;
        let mut probe = Vec::new();
        let probed = canvas
            .children
            .iter()
            .try_for_each(|child| self.element(child, None, &mut probe));
        self.space = outer;
        probed?;
        Ok(probe.iter().any(|command| {
            super::classify::extent(command, Transform::IDENTITY)
                .is_none_or(|marks| !viewport.contains(marks))
        }))
    }

    /// The tiles of [`Self::tiled`]: `canvas` moved to each viewport of `columns` by `rows` and
    /// clipped to it, inside `region`.
    fn tiles_over(
        &mut self,
        (canvas, [x, y, width, height], brush_to_list): (&Element, [f32; 4], Transform),
        ((columns, rows), reach): (TileSpans, Option<&Reach>),
        (region, cuts): (Option<ClipId>, bool),
        out: &mut Vec<Command>,
    ) -> Result<(), ReadError> {
        let mut tile = Path::new();
        tile.push(PathCommand::MoveTo(Point::new(x, y)));
        tile.push(PathCommand::LineTo(Point::new(x + width, y)));
        tile.push(PathCommand::LineTo(Point::new(x + width, y + height)));
        tile.push(PathCommand::LineTo(Point::new(x, y + height)));
        tile.push(PathCommand::Close);
        // The spans come from `fill_tiled`'s `span`, whole numbers at most `MOST_TILES_ACROSS`
        // apart, so they are exact as `i32` and back.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "whole numbers of tiles within MOST_TILES_ACROSS, as the comment above says"
        )]
        let (first, last) = (columns.0 as i32, (columns.1 as i32).saturating_sub(1));
        let mut row = rows.0;
        while row < rows.1 {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a whole number of tiles, as the comment above says"
            )]
            let sites = reach.map_or_else(
                || vec![(first, last)],
                |reach| reach.row(row as i32, (first, last)),
            );
            for column in sites.into_iter().flat_map(|(low, high)| low..=high) {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a tile index within MOST_TILES_ACROSS, exact in f32"
                )]
                let column = column as f32;
                let placed = super::tiles::then_wide(
                    Transform::translate(column * width, row * height),
                    brush_to_list,
                );
                let cut = if cuts {
                    self.list
                        .add_clip(Clip {
                            path: tile.clone(),
                            transform: placed,
                            fill_rule: FillRule::NonZero,
                            parent: region,
                        })
                        .map_err(ReadError::Table)?
                        .into()
                } else {
                    region
                };
                self.space = placed;
                for child in &canvas.children {
                    self.element(child, cut, out)?;
                }
            }
            row += 1.0;
        }
        Ok(())
    }

    /// A `VisualBrush` whose visual is an aliased canvas of triangles as the mesh a consumer that
    /// honours section 10.2's `RenderOptions.EdgeMode` draws (`super::mesh`'s construction read
    /// backwards, ADR 4704), or `None` for another brush.
    ///
    /// Each convex polygon — a triangle, or a band of one (ADR 4846) — is read as the fan of
    /// triangles from its first corner, its points in the path's space, and its corners are what
    /// its brush gives them: a solid colour's three times; a two-stop gradient whose corners all lie within
    /// it, the colour at each, which is exact, the brush being affine across the triangle; any
    /// other gradient, the offset of each corner measured in the list's space (section 18.3.2 step
    /// 8), under the one ramp every such triangle of the mesh must share.
    fn mesh(
        &self,
        fill: &Element,
        transform: Transform,
        alpha: f32,
    ) -> Result<Option<Shading>, ReadError> {
        let Some(brush) = fill.child("VisualBrush") else {
            return Ok(None);
        };
        let unexpected = |what: &str| ReadError::Unexpected(format!("a mesh's {what}"));
        brush.only(&[
            "Viewbox",
            "ViewboxUnits",
            "Viewport",
            "ViewportUnits",
            "TileMode",
        ])?;
        if brush.required("Viewbox")? != brush.required("Viewport")?
            || brush.required("ViewboxUnits")? != "Absolute"
            || brush.required("ViewportUnits")? != "Absolute"
            || brush.required("TileMode")? != "None"
        {
            return Err(unexpected("box"));
        }
        let canvas = match brush
            .child("VisualBrush.Visual")
            .map(|visual| visual.children.as_slice())
        {
            Some([canvas]) if canvas.name == "Canvas" => canvas,
            _ => return Err(unexpected("visual")),
        };
        canvas.only(&["RenderOptions.EdgeMode"])?;
        if canvas.required("RenderOptions.EdgeMode")? != "Aliased" {
            return Err(unexpected("edge mode"));
        }
        let mut triangles = Vec::with_capacity(canvas.children.len());
        let mut shared: Option<Ramp> = None;
        for element in &canvas.children {
            if element.name != "Path" {
                return Err(ReadError::Unexpected(element.name.clone()));
            }
            let (_, path) = self.data(element.required("Data")?)?;
            let points = match path.commands() {
                [PathCommand::MoveTo(first), lines @ .., PathCommand::Close]
                    if lines.len() >= 2 =>
                {
                    let mut points = vec![*first];
                    for command in lines {
                        let PathCommand::LineTo(point) = command else {
                            return Err(unexpected("polygon"));
                        };
                        points.push(*point);
                    }
                    points
                }
                _ => return Err(unexpected("polygon")),
            };
            let corners = if let Some(colour) = element.attribute("Fill") {
                element.only(&["Data", "Fill"])?;
                vec![self.colour(colour, alpha)?; points.len()]
                    .into_iter()
                    .map(Corner::Colour)
                    .collect::<Vec<_>>()
            } else {
                element.only(&["Data"])?;
                let brush_fill = element
                    .child("Path.Fill")
                    .ok_or_else(|| unexpected("triangle with no brush"))?;
                brush_corners(brush_fill, &points, transform, alpha, &mut shared)?
            };
            fan(&points, &corners, &mut triangles)?;
        }
        Ok(Some(Shading {
            kind: Arc::new(ShadingKind::Mesh {
                triangles: triangles.into(),
                patches: None,
                ramp: shared,
            }),
            // The triangles' points are the element's, and the element's space goes into the
            // list's, where a display list places a shading (ADR 4840).
            transform,
            background: None,
            anti_alias: false,
        }))
    }

    /// A `Data` attribute: a resource reference or inline geometry.
    fn data(&self, text: &str) -> Result<(Option<FillRule>, Arc<Path>), ReadError> {
        if let Some(key) = text
            .strip_prefix("{StaticResource ")
            .and_then(|rest| rest.strip_suffix('}'))
        {
            let (rule, path) = self
                .resources
                .get(key)
                .ok_or_else(|| ReadError::Missing(format!("the resource {key}")))?;
            return Ok((Some(*rule), Arc::clone(path)));
        }
        let (rule, path) = parse_path_data(text)?;
        Ok((rule, Arc::new(path)))
    }
}

/// What a brush gives one corner of a polygon on a mesh's aliased canvas.
#[derive(Clone, Copy)]
enum Corner {
    Colour(Color),
    Parameter(f32),
}

/// A convex polygon as the fan of triangles from its first corner, `corners` what its brush gives
/// each of `points` (ADR 4848): its brush being affine across it, each triangle's corners carry it.
fn fan(
    points: &[Point],
    corners: &[Corner],
    triangles: &mut Vec<Triangle>,
) -> Result<(), ReadError> {
    let (Some((first, points)), Some((first_corner, corners))) =
        (points.split_first(), corners.split_first())
    else {
        return Err(ReadError::Unexpected("a mesh's empty polygon".to_owned()));
    };
    for (pair, pair_corners) in points.windows(2).zip(corners.windows(2)) {
        let triangle_corners = match [*first_corner, pair_corners[0], pair_corners[1]] {
            [Corner::Colour(a), Corner::Colour(b), Corner::Colour(c)] => {
                Corners::Colours([a, b, c])
            }
            [
                Corner::Parameter(a),
                Corner::Parameter(b),
                Corner::Parameter(c),
            ] => Corners::Parameters([a, b, c]),
            _ => {
                return Err(ReadError::Unexpected(
                    "a mesh's polygon's corners".to_owned(),
                ));
            }
        };
        triangles.push(Triangle {
            points: [*first, pair[0], pair[1]],
            corners: triangle_corners,
        });
    }
    Ok(())
}

/// What a polygon's gradient brush gives each of its `points`: the colour at each where the brush
/// is two stops spanning every corner, which is exact, the brush being affine across it; otherwise
/// the offset of each, measured in the list's space (section 18.3.2 step 8), under the one ramp
/// `shared` every such polygon of the mesh must share.
fn brush_corners(
    brush_fill: &Element,
    points: &[Point],
    transform: Transform,
    alpha: f32,
    shared: &mut Option<Ramp>,
) -> Result<Vec<Corner>, ReadError> {
    let Some(Shading { kind, .. }) = gradient(brush_fill, transform, alpha)? else {
        return Err(ReadError::Unexpected(
            "a mesh's triangle's brush".to_owned(),
        ));
    };
    let ShadingKind::Axial {
        start, end, ramp, ..
    } = kind.as_ref()
    else {
        return Err(ReadError::Unexpected(
            "a mesh's triangle's brush".to_owned(),
        ));
    };
    let span = Point::new(end.x - start.x, end.y - start.y);
    let length = span.x.mul_add(span.x, span.y * span.y);
    let placed: Vec<Point> = points.iter().map(|point| transform.apply(*point)).collect();
    let offsets: Vec<f32> = placed
        .iter()
        .map(|at| (at.x - start.x).mul_add(span.x, (at.y - start.y) * span.y) / length)
        .collect();
    // A corner within a ten-thousandth of the brush's ends is on it: the writer placed
    // it there, a band's corners on the brush's very ends, and the arithmetic above is
    // single precision over a band whose length may be thousands of units. The colour
    // a ten-thousandth moves is under a two-hundredth of a level. A band a fraction of a
    // unit long, in a triangle's corner, is held to its points' own rounding instead: a
    // few units in the last place of its largest coordinate, over its length (ADR 4878).
    let largest = placed
        .iter()
        .chain([start, end])
        .fold(0.0_f32, |most, at| most.max(at.x.abs()).max(at.y.abs()));
    let slack = (8.0 * f32::EPSILON * largest / length.sqrt()).max(1.0e-4);
    let within = offsets
        .iter()
        .all(|offset| (-slack..=1.0 + slack).contains(offset));
    let ends = matches!(ramp.stops.as_ref(), [first, last] if first.at <= 0.0 && last.at >= 1.0);
    if within && ends {
        Ok(offsets
            .iter()
            .map(|offset| Corner::Colour(ramp.colour_at(offset.clamp(0.0, 1.0))))
            .collect())
    } else {
        match shared {
            Some(held) if held != ramp => {
                return Err(ReadError::Unexpected("a mesh's ramps".to_owned()));
            }
            Some(_) => {}
            None => *shared = Some(ramp.clone()),
        }
        Ok(offsets.into_iter().map(Corner::Parameter).collect())
    }
}

/// A `LinearGradientBrush` or `RadialGradientBrush` as the shading section 18.3 draws it
/// (`super::gradient`'s construction read backwards, ADR 4509), or `None` for another brush.
///
/// `transform` is the path's `RenderTransform`, `alpha` its `Opacity`. Section 18.3.2 step 8
/// measures an axial gradient's perpendiculars after every transform, so its points are taken into
/// the list's space and the shading placed there, as a display list places every shading (ADR
/// 4840); section 18.3.3's
/// ellipses from a radius of 0 at `GradientOrigin` are §8.7.4.5.4's circles with a first radius of
/// 0. `Pad` extends both ends.
fn gradient(
    fill: &Element,
    transform: Transform,
    alpha: f32,
) -> Result<Option<Shading>, ReadError> {
    let (brush, radial) = match (
        fill.child("LinearGradientBrush"),
        fill.child("RadialGradientBrush"),
    ) {
        (Some(brush), None) => (brush, false),
        (None, Some(brush)) => (brush, true),
        _ => return Ok(None),
    };
    let geometry: &[&str] = if radial {
        &[
            "Center",
            "GradientOrigin",
            "RadiusX",
            "RadiusY",
            "Transform",
        ]
    } else {
        &["StartPoint", "EndPoint"]
    };
    let allowed: Vec<&str> = ["MappingMode", "SpreadMethod", "ColorInterpolationMode"]
        .into_iter()
        .chain(geometry.iter().copied())
        .collect();
    brush.only(&allowed)?;
    for (name, value) in [
        ("MappingMode", "Absolute"),
        ("SpreadMethod", "Pad"),
        ("ColorInterpolationMode", "SRgbLinearInterpolation"),
    ] {
        if brush.required(name)? != value {
            return Err(ReadError::Unexpected(format!(
                "<{}> with {name}",
                brush.name
            )));
        }
    }
    let ramp = gradient_stops(brush, alpha)?;
    let point = |name: &str| -> Result<Point, ReadError> {
        match markup::numbers(brush.required(name)?).as_deref() {
            Some(&[x, y]) => Ok(Point::new(x, y)),
            _ => Err(ReadError::Unexpected(format!(
                "<{}> with {name}",
                brush.name
            ))),
        }
    };
    let (kind, placed) = if radial {
        let radius = number(brush.required("RadiusX")?)?;
        // The writer states one radius twice, so the two are the same number exactly.
        if number(brush.required("RadiusY")?)?.to_bits() != radius.to_bits() {
            return Err(ReadError::Unexpected(
                "an elliptical radial gradient".to_owned(),
            ));
        }
        // The brush's own `Transform` into the element's space, then the element's into the
        // list's, where a display list places a shading (ADR 4840).
        let placed = brush
            .attribute("Transform")
            .map_or(Ok(Transform::IDENTITY), parse_matrix)?
            .then(transform);
        (
            ShadingKind::Radial {
                start: point("GradientOrigin")?,
                start_radius: 0.0,
                end: point("Center")?,
                end_radius: radius,
                ramp,
                extend: (true, true),
            },
            placed,
        )
    } else {
        (
            ShadingKind::Axial {
                start: transform.apply(point("StartPoint")?),
                end: transform.apply(point("EndPoint")?),
                ramp,
                extend: (true, true),
            },
            Transform::IDENTITY,
        )
    };
    Ok(Some(Shading {
        kind: Arc::new(kind),
        transform: placed,
        background: None,
        anti_alias: false,
    }))
}

fn gradient_stops(brush: &Element, alpha: f32) -> Result<Ramp, ReadError> {
    let stops_name = format!("{}.GradientStops", brush.name);
    let listed = brush
        .child(&stops_name)
        .ok_or_else(|| ReadError::Missing(stops_name.clone()))?;
    let mut stops = Vec::with_capacity(listed.children.len());
    for stop in &listed.children {
        if stop.name != "GradientStop" {
            return Err(ReadError::Unexpected(stop.name.clone()));
        }
        stop.only(&["Color", "Offset"])?;
        stops.push(Stop {
            at: number(stop.required("Offset")?)?,
            colour: markup::parse_stop_colour(stop.required("Color")?, alpha)?,
        });
    }
    if stops.is_empty() {
        return Err(ReadError::Missing("a gradient stop".to_owned()));
    }
    let ramp = Ramp {
        stops: stops.into(),
    };
    Ok(ramp)
}

fn number(text: &str) -> Result<f32, ReadError> {
    // The text is carried, which says everything the float parser's refusal does.
    text.parse::<f32>()
        .map_err(|_| ReadError::Syntax(markup::syntax("a number", text)))
}

/// Section 18.6's pen back into §8.4.3's parameters.
fn pen(element: &Element) -> Result<Stroke, ReadError> {
    element.only(&[
        "Data",
        "Stroke",
        "Opacity",
        "RenderTransform",
        "StrokeThickness",
        "StrokeStartLineCap",
        "StrokeEndLineCap",
        "StrokeDashCap",
        "StrokeLineJoin",
        "StrokeMiterLimit",
        "StrokeDashArray",
        "StrokeDashOffset",
    ])?;
    let width = number(element.required("StrokeThickness")?)?;
    let cap = match element.required("StrokeStartLineCap")? {
        "Flat" => LineCap::Butt,
        "Round" => LineCap::Round,
        "Square" => LineCap::Square,
        other => return Err(ReadError::Unexpected(format!("a cap {other}"))),
    };
    let join = match element.required("StrokeLineJoin")? {
        "Miter" => LineJoin::Miter,
        "Bevel" => LineJoin::Bevel,
        "Round" => LineJoin::Round,
        other => return Err(ReadError::Unexpected(format!("a join {other}"))),
    };
    let miter_limit = element
        .attribute("StrokeMiterLimit")
        .map_or(Ok(10.0), number)?;
    let thickness = f64::from(width);
    let multiple = |text: &str| -> Result<f32, ReadError> {
        // The text is carried, which says everything the float parser's refusal does.
        let value: f64 = text.parse().map_err(|_| markup::syntax("a dash", text))?;
        // The writer divided the list's `f32` by the width in `f64`; the product rounds back.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the writer's own f32, divided and multiplied back"
        )]
        let length = (value * thickness) as f32;
        Ok(length)
    };
    let dash_array = match element.attribute("StrokeDashArray") {
        Some(text) => text
            .split(' ')
            .filter(|piece| !piece.is_empty())
            .map(multiple)
            .collect::<Result<Vec<f32>, _>>()?,
        None => Vec::new(),
    };
    let dash_phase = element
        .attribute("StrokeDashOffset")
        .map_or(Ok(0.0), multiple)?;
    Ok(Stroke {
        width,
        adjust: false,
        cap,
        join,
        miter_limit,
        dash_array,
        dash_phase,
    })
}

/// A cluster mapping `(code units, glyphs)` where one is stated, a glyph index and its advance.
type GlyphMapping<'a> = (Option<(usize, usize)>, usize, &'a str);

/// The most tiles a tiled brush is read back over along one side of the region it fills.
const MOST_TILES_ACROSS: f32 = 4_096.0;

/// What a tiled brush fills: a fill's region, or a stroke's (ADR 5045).
#[derive(Debug, Clone, Copy)]
enum Area<'a> {
    /// The path's interior under the transform to the list's space and the rule.
    Fill(&'a Path, Transform, FillRule),
    /// The outline the stroke deposits around the path under the transform to the list's space.
    Stroke(&'a Path, Transform, &'a Stroke),
}

/// The columns and the rows of tiles a region reaches, each from its first to past its last.
type TileSpans = ((f32, f32), (f32, f32));

/// The tiles a fill's interior reaches (ADR 5063), by the scan the interpretation cut its lattice
/// with, in the brush's space (`into_brush` from the list's) over a lattice of `step` whose cell box
/// is `viewport`; `None` for a stroke, whose hull is taken whole as the oracle takes it.
fn reach_of(
    area: &Area<'_>,
    into_brush: Transform,
    step: (f32, f32),
    viewport: Rect,
) -> Option<Reach> {
    match *area {
        Area::Fill(path, to_list, rule) => Reach::of(
            path,
            super::tiles::then_wide(to_list, into_brush),
            rule,
            step,
            (viewport.min.x, viewport.max.x),
            (viewport.min.y, viewport.max.y),
        ),
        Area::Stroke(..) => None,
    }
}

/// A `<Path>`'s tiled `VisualBrush` in its `Path.Stroke` (ADR 5045): one whose `TileMode` is
/// `Tile`.
fn tiled_stroke_brush(element: &Element) -> Option<&Element> {
    element
        .child("Path.Stroke")?
        .child("VisualBrush")
        .filter(|brush| brush.attribute("TileMode") == Some("Tile"))
}

/// A `<Path>`'s tiled `VisualBrush` (ADR 4981): one whose `TileMode` is `Tile`.
fn tiled_brush(element: &Element) -> Option<&Element> {
    element
        .child("Path.Fill")?
        .child("VisualBrush")
        .filter(|brush| brush.attribute("TileMode") == Some("Tile"))
}

/// What fills a `<Glyphs>` run's glyphs.
enum RunFill<'e> {
    /// No `Fill`: the run states its text alone (ADR 4877).
    Nothing,
    /// A colour.
    Paint(Paint),
    /// ADR 5030's probe: a tiled `VisualBrush`, and the run's `RenderTransform` its space is under.
    Tiled(&'e Element, Transform),
}

/// A `<Glyphs>` run's tiled `VisualBrush` (ADR 5030's probe): its `Glyphs.Fill`'s, where its
/// `TileMode` is `Tile`.
fn tiled_run_brush(element: &Element) -> Option<&Element> {
    element
        .child("Glyphs.Fill")?
        .child("VisualBrush")
        .filter(|brush| brush.attribute("TileMode") == Some("Tile"))
}

/// A glyph's transform from its run's: `RenderTransform` times the em size with y flipped back,
/// moved `along` ems down the baseline (`runs` states the construction).
fn glyph_transform(render: Transform, em: f64, along: f64) -> Transform {
    let [m11, m12, m21, m22] = [render.a, render.b, render.c, render.d].map(f64::from);
    let x = along * em;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the writer's f32s, scaled by a power of two and moved along the baseline"
    )]
    let transform = Transform::new(
        (m11 * em) as f32,
        (m12 * em) as f32,
        (-m21 * em) as f32,
        (-m22 * em) as f32,
        (f64::from(render.e) + m11 * x) as f32,
        (f64::from(render.f) + m12 * x) as f32,
    );
    transform
}

/// Where check 1 places a glyph: the centre of its outline's box, or its origin where it has none.
fn centre_of(outline: &Path, transform: Transform) -> Point {
    outline
        .hull()
        .map_or(Point::new(transform.e, transform.f), |hull| {
            transform.apply(Point::new(
                f32::midpoint(hull.min.x, hull.max.x),
                f32::midpoint(hull.min.y, hull.max.y),
            ))
        })
}

/// One entry of section 12.1.3's `Indices` as the writer states it: an optional cluster mapping
/// `(k:n)` of nonzero counts, a glyph index, and an optional advance.
fn glyph_mapping(entry: &str) -> Option<GlyphMapping<'_>> {
    let (cluster, rest) = match entry.strip_prefix('(') {
        Some(rest) => {
            let (inside, rest) = rest.split_once(')')?;
            let (code_units, glyphs) = inside.split_once(':').unwrap_or((inside, "1"));
            let code_units: usize = code_units.parse().ok()?;
            let glyphs: usize = glyphs.parse().ok()?;
            if code_units == 0 || glyphs == 0 {
                return None;
            }
            (Some((code_units, glyphs)), rest)
        }
        None => (None, entry),
    };
    let (glyph, advance) = rest.split_once(',').unwrap_or((rest, ""));
    Some((cluster, glyph.parse().ok()?, advance))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 3986 section 5.2.4's dot segments, resolved against the referring part.
    #[test]
    fn a_relative_reference_resolves_beside_its_part() {
        let page = "/Documents/1/Pages/1.fpage";
        assert_eq!(
            resolve("/Documents/1/FixedDocument.fdoc", "Pages/1.fpage"),
            Ok(page.to_owned())
        );
        assert_eq!(
            resolve(page, "../../../Resources/Fonts/a.odttf"),
            Ok("/Resources/Fonts/a.odttf".to_owned())
        );
        assert_eq!(
            resolve(
                "/FixedDocumentSequence.fdseq",
                "./Documents/1/FixedDocument.fdoc"
            ),
            Ok("/Documents/1/FixedDocument.fdoc".to_owned())
        );
    }

    /// ECMA-388's \[M2.80] to \[M2.82], read as Windows' object model reads them (ADR 4549).
    #[test]
    fn a_reference_that_is_not_relative_path_is_refused() {
        let page = "/Documents/1/Pages/1.fpage";
        for reference in [
            "/Resources/Images/0.png",
            "//host/Resources/Images/0.png",
            "pack://file/Resources/Images/0.png",
            "file:Resources/Images/0.png",
            "../../../../Resources/Images/0.png",
            "",
        ] {
            assert_eq!(
                resolve(page, reference),
                Err(ReadError::NotRelative {
                    part: page.to_owned(),
                    reference: reference.to_owned(),
                }),
                "{reference}"
            );
        }
    }

    /// A package whose sequence references its document by absolute path is refused before any
    /// page is read, as Windows refuses it.
    #[test]
    fn a_sequence_naming_its_document_by_absolute_path_is_refused() {
        let entry = |name: &str, text: String| {
            (
                zip::Entry {
                    name: name.to_owned(),
                    data: text.into_bytes(),
                },
                false,
            )
        };
        let package = zip::write(&[
            entry(
                "_rels/.rels",
                format!(
                    "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
                     <Relationship Id=\"R0\" Type=\"{}\" Target=\"{}\"/></Relationships>",
                    names::START_PART,
                    names::SEQUENCE
                ),
            ),
            entry(
                names::SEQUENCE.trim_start_matches('/'),
                format!(
                    "<FixedDocumentSequence xmlns=\"{}\"><DocumentReference Source=\"{}\"/>\
                     </FixedDocumentSequence>",
                    names::NAMESPACE,
                    names::DOCUMENT
                ),
            ),
        ])
        .expect("two small entries zip");
        assert_eq!(
            read(&package, &Limits::default()).err(),
            Some(ReadError::NotRelative {
                part: names::SEQUENCE.to_owned(),
                reference: names::DOCUMENT.to_owned(),
            })
        );
    }

    #[test]
    fn bytes_that_are_not_a_package_are_refused() {
        assert!(read(b"not a zip", &Limits::default()).is_err());
        assert!(read(&[], &Limits::default()).is_err());
    }
}
