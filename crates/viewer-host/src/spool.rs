//! The print spool: a PDF whose every page is one image of this program's drawing of a page.
//!
//! RFC 0009 section 2.8 names the container, and the owner adopted its reading (`doc/questions/A254`,
//! question 1): a spool is a PDF whose every page is one image `XObject` of this program's
//! raster, a transport envelope a print system alone consumes. **No mark in it is invented**,
//! which is the authoring line's test: the image is the producer's page as this program drew it,
//! the content stream is one `Do` that places it at the sheet's corner, and everything else is
//! structure (`CLAUDE.md`, *Authoring content from nothing*; ADR 3910).
//!
//! # What the image's colourants are
//!
//! Two shapes, and the printer decides which a job is spooled in:
//!
//! - **RGB**, eight bits a channel, in `DeviceRGB`: the page as every window draws it, which is
//!   what a print system colour-manages onto paper today.
//! - **CMYK through the page's output intent**, eight bits a channel, in an `ICCBased` space whose
//!   stream is the intent's own `/DestOutputProfile`. The colourants are
//!   `pdf_model::print_conversion`'s, which is §14.11.5's Table 401: "the output transformation uses
//!   the profile's 'from CIE' information (BToA in ICC terminology)". Stating the same profile as
//!   the image's space says what the numbers mean in the only terms that are true: §8.6.5.5's
//!   `ICCBased` space is how a PDF says "these four numbers are this press's".
//!
//! # Why a hand-written writer
//!
//! The file has five kinds of object and no cross-reference to resolve, so it is written here
//! rather than through `pdf_transform`, whose writer is a rewrite of an existing document and whose
//! crate a window does not link. Each page is compressed as it is added, so a job holds its
//! compressed pages and one raster at a time, never every raster.

use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::Arc;

use flate2::Compression;
use flate2::write::ZlibEncoder;

use pdf_model::icc::Rendering;
use pdf_model::output_intent::PrintPress;
use pdf_model::print_conversion::{NotAPress, PrintConversion, RasterShape, rgb_on_paper};

/// The colourants one spooled page carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colourants {
    /// `DeviceRGB`, the page as the screen draws it.
    Rgb,
    /// The page's output intent's four colourants, through its `B2A` table.
    PressCmyk,
}

/// Why a page could not be spooled.
#[derive(Debug, thiserror::Error)]
pub enum SpoolError {
    /// The raster is not the shape it says it is.
    #[error("the page's raster cannot be spooled: {0}")]
    Shape(#[from] RasterShape),
    /// The press the page names cannot be converted into.
    #[error("the page cannot be spooled in its press's colourants: {0}")]
    Press(#[from] NotAPress),
    /// Compressing the image failed.
    #[error("compressing the page's image failed: {0}")]
    Compress(#[from] std::io::Error),
    /// The sheet's size in points is not a finite positive number.
    #[error("a spooled page needs a finite positive size, not {0} × {1} points")]
    Size(f32, f32),
    /// The page would take the finished file past the most a spool may hold ([`MOST`]).
    #[error(
        "with it the job is larger than the {} MiB this program holds of one; print fewer pages at \
         a time",
        .0 / (1024 * 1024)
    )]
    Full(usize),
}

/// The most a finished spool may come to: two gibibytes, a choice (ADR 9678).
///
/// A spool is held in memory until the printer has it, so its size is a budget. At 600 dots an inch
/// this one holds about a thousand pages of text, at 2 MiB each, or thirty of photographs, at 66. It
/// is also inside what the container can say, whose cross-reference offsets have ten digits
/// (§7.5.4).
pub const MOST: usize = 2 * 1024 * 1024 * 1024;

/// Which way the paper a job goes on lies in the printer, which a page is turned to (ADR 9680).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperLies {
    /// Higher than it is wide, which is how a printer states a sheet.
    Upright,
    /// Wider than it is high: a label.
    Across,
}

/// One page of a spool: its objects, and its sheet.
#[derive(Debug, Clone, Copy)]
struct Placed {
    /// The page object's number, held until the paper it goes on is known.
    number: usize,
    /// Its image and its content stream, or nothing for a blank page.
    drawn: Option<(usize, usize)>,
}

/// A spool being written: the file's objects, page by page.
#[derive(Debug)]
pub struct Spool {
    /// The file so far, from the header on.
    out: Vec<u8>,
    /// The byte offset of each object, object `n` at index `n − 1`.
    offsets: Vec<usize>,
    /// The pages, in order.
    pages: Vec<Placed>,
    /// Each page's sheet, in points.
    sizes: Vec<(f32, f32)>,
    /// Each press profile written, with its object number, so that a job of a hundred pages
    /// carries its profile once.
    profiles: Vec<(Arc<[u8]>, usize)>,
    /// Which way the paper lies that pages are turned to, where one is known.
    paper: Option<PaperLies>,
    /// The most the file may come to: [`MOST`], or what a test sets.
    most: usize,
}

/// The object number of the catalog, written last but numbered first.
const CATALOG: usize = 1;
/// The object number of the page tree's root.
const PAGES: usize = 2;

impl Default for Spool {
    fn default() -> Self {
        Self::new()
    }
}

impl Spool {
    /// An empty spool: the header, and two object numbers held for the catalog and page tree.
    #[must_use]
    pub fn new() -> Self {
        // §7.5.2: the comment's four bytes above 127 say the file holds binary data.
        let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        out.shrink_to_fit();
        Self {
            out,
            offsets: vec![0, 0],
            pages: Vec::new(),
            sizes: Vec::new(),
            profiles: Vec::new(),
            paper: None,
            most: MOST,
        }
    }

    /// Turns each page that lies the other way than the paper, a quarter turn counterclockwise.
    ///
    /// The pages of a job go on one paper, which a printer states upright, and `print-scaling`
    /// `none` has it centre and clip a page that does not lie on it as it is (PWG 5100.13 section
    /// 6.2.5). RFC 8011 section 5.2.10's `orientation-requested` is one word for a whole job, and
    /// that section expects a printer to leave it alone for a document format that states the
    /// orientation of its own pages, which it says a printer driver writes there. So it is written
    /// here, page by page, as Table 31's `/Rotate`, and nothing is left for the printer to decide.
    /// The turn is the one that section's `landscape` makes, which keeps the long edge the edge a
    /// job is bound on.
    pub fn lie_on(&mut self, paper: PaperLies) {
        self.paper = Some(paper);
    }

    /// `/Rotate` for a page on a sheet `width` by `height`, clockwise, or nothing where it lies as
    /// its paper does.
    fn turned(&self, (width, height): (f32, f32)) -> &'static str {
        let crosswise = match self.paper {
            None => false,
            Some(PaperLies::Upright) => width > height,
            Some(PaperLies::Across) => height > width,
        };
        if crosswise { " /Rotate 270" } else { "" }
    }

    /// Each page's sheet, in points, in the order they were added.
    #[must_use]
    pub fn sizes(&self) -> &[(f32, f32)] {
        &self.sizes
    }

    /// How many pages the spool holds.
    #[must_use]
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// Adds one drawn page, `width` × `height` points on the sheet.
    ///
    /// Spooled in `press`'s colourants where `press` is given, through its `B2A` table under
    /// `rendering`; in `DeviceRGB` where it is not. The caller decides, because only it knows
    /// whether the printer takes the spool's CMYK at all.
    ///
    /// # Errors
    ///
    /// [`SpoolError`] for a raster of the wrong shape, a press with no `B2A`, a sheet with no
    /// size, or a compressor that failed.
    pub fn add_page(
        &mut self,
        raster: &pdf_render::Raster,
        width: f32,
        height: f32,
        press: Option<(&PrintPress, Rendering)>,
    ) -> Result<Colourants, SpoolError> {
        if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
            return Err(SpoolError::Size(width, height));
        }
        let (samples, space, colourants) = match press {
            Some((press, rendering)) => {
                let conversion = PrintConversion::new(Arc::clone(&press.profile), rendering)?;
                let cmyk = conversion.separate(&raster.data, raster.width, raster.height)?;
                let profile = self.profile_object(&press.bytes)?;
                (
                    cmyk,
                    format!("[/ICCBased {profile} 0 R]"),
                    Colourants::PressCmyk,
                )
            }
            None => (
                rgb_on_paper(&raster.data, raster.width, raster.height)?,
                "/DeviceRGB".to_owned(),
                Colourants::Rgb,
            ),
        };
        self.place(
            &samples,
            &space,
            (raster.width, raster.height),
            width,
            height,
        )?;
        Ok(colourants)
    }

    /// Adds one page drawn in `press`'s own components (ADR 9142), `width` × `height` points on
    /// the sheet: its ink written as it is, under the press's profile, with nothing converted —
    /// §11.4.7's spaces are equivalent, so §8.6.5.7's conversion "from 4 components to 3 and back
    /// to 4" is not made. A page already converted into the press, its §10.5 functions on the
    /// ink (ADR 9206), is written the same way: its ink is as final as a page drawn in the press.
    ///
    /// # Errors
    ///
    /// [`SpoolError`] for ink of the wrong length, a sheet with no size, or a compressor that
    /// failed.
    pub fn add_inked_page(
        &mut self,
        inked: &render_cpu::PressRaster,
        width: f32,
        height: f32,
        press: &PrintPress,
    ) -> Result<(), SpoolError> {
        if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
            return Err(SpoolError::Size(width, height));
        }
        let pixels = (inked.width as usize).saturating_mul(inked.height as usize);
        if inked.cmyk.len() != pixels.saturating_mul(4) {
            return Err(SpoolError::Shape(RasterShape::Length {
                width: inked.width,
                height: inked.height,
                held: inked.cmyk.len(),
            }));
        }
        let profile = self.profile_object(&press.bytes)?;
        self.place(
            &inked.cmyk,
            &format!("[/ICCBased {profile} 0 R]"),
            (inked.width, inked.height),
            width,
            height,
        )
    }

    /// One page of one image: `samples`, eight bits a component in `space`, `pixels` wide and
    /// high, placed over a `width` × `height` point sheet.
    fn place(
        &mut self,
        samples: &[u8],
        space: &str,
        pixels: (u32, u32),
        width: f32,
        height: f32,
    ) -> Result<(), SpoolError> {
        let image = self.stream(
            &format!(
                "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace {space} \
                 /BitsPerComponent 8",
                pixels.0, pixels.1
            ),
            samples,
        )?;
        let sheet = (width, height);
        let (width, height) = (number(width), number(height));
        let content = self.stream(
            "",
            format!("q {width} 0 0 {height} 0 0 cm /P Do Q").as_bytes(),
        )?;
        let number = self.begin();
        self.pages.push(Placed {
            number,
            drawn: Some((image, content)),
        });
        self.sizes.push(sheet);
        Ok(())
    }

    /// Adds a page with no marks on it, the size of the page before it: the back of a leaf, which
    /// shares its paper with the front. Before the first page there is none to share with, and
    /// nothing is added.
    ///
    /// ISO 32000-2 Table 31 gives a page without marks its form, a page object with no
    /// `/Contents`: "\[i\]f this entry is absent, the page shall be empty".
    pub fn add_blank_page(&mut self) {
        if let Some(&sheet) = self.sizes.last() {
            let number = self.begin();
            self.pages.push(Placed {
                number,
                drawn: None,
            });
            self.sizes.push(sheet);
        }
    }

    /// The finished file: the page tree, the catalog, the cross-reference table and trailer.
    #[must_use]
    pub fn finish(mut self) -> Vec<u8> {
        let mut kids = Vec::new();
        for (page, sheet) in std::mem::take(&mut self.pages)
            .into_iter()
            .zip(self.sizes.clone())
        {
            let Placed { number: at, drawn } = page;
            // Table 31 requires `/Resources`, and says of a page with none that "the value of this
            // entry shall be an empty dictionary".
            let marks = drawn.map_or_else(
                || "/Resources << >>".to_owned(),
                |(image, content)| {
                    format!(
                        "/Resources << /XObject << /P {image} 0 R >> >> /Contents {content} 0 R"
                    )
                },
            );
            let turned = self.turned(sheet);
            let (width, height) = (number(sheet.0), number(sheet.1));
            self.object_at(
                at,
                &format!(
                    "<< /Type /Page /Parent {PAGES} 0 R /MediaBox [0 0 {width} {height}]{turned} \
                     {marks} >>"
                ),
            );
            kids.push(format!("{at} 0 R"));
        }
        self.object_at(
            PAGES,
            &format!(
                "<< /Type /Pages /Kids [{}] /Count {} >>",
                kids.join(" "),
                kids.len()
            ),
        );
        self.object_at(CATALOG, &format!("<< /Type /Catalog /Pages {PAGES} 0 R >>"));
        let xref = self.out.len();
        let size = self.offsets.len().saturating_add(1);
        let mut table = format!("xref\n0 {size}\n0000000000 65535 f \n");
        for offset in &self.offsets {
            // Writing into a `String` cannot fail.
            let _ = writeln!(table, "{offset:010} 00000 n ");
        }
        let _ = write!(
            table,
            "trailer\n<< /Size {size} /Root {CATALOG} 0 R >>\nstartxref\n{xref}\n%%EOF\n"
        );
        self.out.extend_from_slice(table.as_bytes());
        self.out
    }

    /// The object number of `bytes` as an `ICCBased` stream, written the first time it is asked.
    fn profile_object(&mut self, bytes: &Arc<[u8]>) -> Result<usize, SpoolError> {
        if let Some((_, number)) = self
            .profiles
            .iter()
            .find(|(held, _)| Arc::ptr_eq(held, bytes) || held.as_ref() == bytes.as_ref())
        {
            return Ok(*number);
        }
        let number = self.stream("/N 4", bytes)?;
        self.profiles.push((Arc::clone(bytes), number));
        Ok(number)
    }

    /// Writes a compressed stream with `entries` beside its filter and length.
    fn stream(&mut self, entries: &str, data: &[u8]) -> Result<usize, SpoolError> {
        // Fast rather than small: the spool is read once, by a print system on this machine or
        // its network, and the time a page waits for the compressor is time the job waits.
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(data)?;
        let compressed = encoder.finish()?;
        if self.out.len().saturating_add(compressed.len()) > self.most {
            return Err(SpoolError::Full(self.most));
        }
        let number = self.begin();
        self.out.extend_from_slice(
            format!(
                "{number} 0 obj\n<< {entries} /Filter /FlateDecode /Length {} >>\nstream\n",
                compressed.len()
            )
            .as_bytes(),
        );
        self.out.extend_from_slice(&compressed);
        self.out.extend_from_slice(b"\nendstream\nendobj\n");
        Ok(number)
    }

    /// Writes object `number`, one of the two held by [`Self::new`] or a page's.
    fn object_at(&mut self, number: usize, body: &str) {
        if let Some(offset) = self.offsets.get_mut(number.saturating_sub(1)) {
            *offset = self.out.len();
        }
        self.out
            .extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }

    /// Records where the next object starts, and returns its number.
    fn begin(&mut self) -> usize {
        self.offsets.push(self.out.len());
        self.offsets.len()
    }
}

/// What spooling a granted print came to.
#[derive(Debug)]
pub struct Spooled {
    /// The container, finished.
    pub bytes: Vec<u8>,
    /// How many pages went in a press's colourants, and how many in the screen's RGB.
    pub in_press: usize,
    /// How many pages went in `DeviceRGB`.
    pub in_rgb: usize,
    /// What a person is owed about the job, already worded: each page's reports, a page that did
    /// not print and why, and the press a page was converted into.
    pub notes: Vec<String>,
}

/// A granted print being spooled one drawn page at a time: the container and what the job is owed.
///
/// [`spool_granted`] drives one from a viewer in this thread; a window drives one from the pages
/// its print job draws off the toolkit's thread (`crate::print_route::PressJob`). Both add a page
/// the one way, so the same page leaves the same sentences and the same samples whichever drove it.
#[derive(Debug)]
pub struct SpoolingJob {
    /// The container so far.
    spool: Spool,
    /// What a person is owed about the job, in the order it arose.
    notes: Vec<String>,
    /// Pages in a press's colourants.
    in_press: usize,
    /// Pages in `DeviceRGB`.
    in_rgb: usize,
    /// Each press a page went in, named once for the job.
    presses_named: Vec<String>,
    /// The presses already named as printing pages drawn in their own components, so each is
    /// said once.
    drawn_in_named: Vec<String>,
    /// The pixels a point every page was drawn at.
    scale: f32,
    /// The printer's answer: whether a page drawn through a press goes in its colourants.
    press_cmyk: bool,
    /// The transform and compensation a press conversion is made under.
    rendering: Rendering,
    /// Why the first page the container lacks is not in it, where it lacks one.
    left_out: Option<String>,
}

impl SpoolingJob {
    /// An empty job whose pages are drawn at `scale` pixels a point. `press_cmyk` is the printer's
    /// answer ([`crate::print_submission::Accepts::press_cmyk`]).
    #[must_use]
    pub fn new(scale: f32, press_cmyk: bool, rendering: Rendering) -> Self {
        Self {
            spool: Spool::new(),
            notes: Vec::new(),
            in_press: 0,
            in_rgb: 0,
            presses_named: Vec::new(),
            drawn_in_named: Vec::new(),
            scale,
            press_cmyk,
            rendering,
            left_out: None,
        }
    }

    /// A side of the paper left blank after the page before it ([`Spool::add_blank_page`]).
    pub fn add_blank(&mut self) {
        self.spool.add_blank_page();
    }

    /// Why the first page the container lacks is not in it, or `None` while it holds every page
    /// it was given. What follows is the caller's: a window's job stops there with nothing sent
    /// (ADR 9677), and [`spool_granted`] hands back what it has with the sentence among its notes.
    #[must_use]
    pub fn left_out(&self) -> Option<&str> {
        self.left_out.as_deref()
    }

    /// A page the container lacks, said.
    fn leave_out(&mut self, why: String) {
        if self.left_out.is_none() {
            self.left_out = Some(why.clone());
        }
        self.notes.push(why);
    }

    /// The core handed over no page for `index`, zero-based: left out, and said.
    pub fn not_given(&mut self, index: usize) {
        self.leave_out(crate::printing::not_to_print(index));
    }

    /// One page once its draw is over: its sentences kept, and its raster, where it has one, added
    /// in `press`'s colourants where the printer takes them and the press converts, otherwise in
    /// the screen's RGB.
    ///
    /// A page whose press has no `B2A` goes in RGB and says so: the conversion Table 401 names is
    /// that table, and nothing stands in for it.
    pub fn add_sheet(&mut self, sheet: crate::printing::PrintedSheet, press: Option<&PrintPress>) {
        let number = sheet.page.saturating_add(1);
        if !sheet.drew() {
            let why = sheet.undrawn();
            // The page's own refusal is the last of its reports, so it is said once.
            let mut reports = sheet.reports;
            reports.pop();
            self.notes.extend(reports);
            self.leave_out(why);
            return;
        }
        self.notes.extend(sheet.reports);
        if let Some(inked) = sheet.inked {
            self.add_inked(number, &inked, press);
            return;
        }
        if let Some(converted) = sheet.converted {
            self.add_converted(number, &converted, press);
            return;
        }
        let Some(raster) = sheet.raster else {
            return;
        };
        let (width, height) = (
            raster_points(raster.width, self.scale),
            raster_points(raster.height, self.scale),
        );
        let press = press.filter(|_| self.press_cmyk);
        let rendering = self.rendering;
        let added = match self.spool.add_page(
            &raster,
            width,
            height,
            press.map(|press| (press, rendering)),
        ) {
            Err(SpoolError::Press(refusal)) => {
                self.notes.push(format!(
                    "page {number} prints as the screen shows it, not through its output intent: {refusal}"
                ));
                self.spool.add_page(&raster, width, height, None)
            }
            other => other,
        };
        match added {
            Ok(Colourants::PressCmyk) => self.converted_into(press),
            Ok(Colourants::Rgb) => self.in_rgb = self.in_rgb.saturating_add(1),
            Err(error) => self.leave_out(format!("page {number} did not print: {error}")),
        }
    }

    /// One more page in a press's colourants through its `B2A` table, the press said once a job.
    fn converted_into(&mut self, press: Option<&PrintPress>) {
        self.in_press = self.in_press.saturating_add(1);
        let named = press
            .and_then(|press| press.intent.condition.clone())
            .unwrap_or_else(|| "its output intent's press".to_owned());
        if !self.presses_named.contains(&named) {
            self.notes.push(format!(
                "printing in the colourants of {named}, through the output intent's \
                 \"from CIE\" table (ISO 32000-2 §14.11.5)"
            ));
            self.presses_named.push(named);
        }
    }

    /// A page converted into its press on its own thread, its §10.5 functions already on the
    /// press's components (ADR 9206): written as it came, under the press's profile. Only a job
    /// that spools in the press's colourants asks for one, so one reaching a job that does not is
    /// said and left out, as [`Self::add_inked`] leaves out a page drawn in the press.
    fn add_converted(
        &mut self,
        number: usize,
        converted: &render_cpu::PressRaster,
        press: Option<&PrintPress>,
    ) {
        let Some(press) = press.filter(|_| self.press_cmyk) else {
            self.leave_out(format!(
                "page {number} did not print: it was converted into its press's colourants, \
                 which this job does not send"
            ));
            return;
        };
        let (width, height) = (
            raster_points(converted.width, self.scale),
            raster_points(converted.height, self.scale),
        );
        match self.spool.add_inked_page(converted, width, height, press) {
            Ok(()) => self.converted_into(Some(press)),
            Err(error) => self.leave_out(format!("page {number} did not print: {error}")),
        }
    }

    /// A page drawn in its press's own components, written as drawn (ADR 9142). Only a job that
    /// spools in the press's colourants asks for such a page, so one reaching a job that does not,
    /// or with no press beside it, is said and left out rather than sent in colours nobody chose.
    fn add_inked(
        &mut self,
        number: usize,
        inked: &render_cpu::PressRaster,
        press: Option<&PrintPress>,
    ) {
        let Some(press) = press.filter(|_| self.press_cmyk) else {
            self.leave_out(format!(
                "page {number} did not print: it was drawn in its press's colourants, which this \
                 job does not send"
            ));
            return;
        };
        let (width, height) = (
            raster_points(inked.width, self.scale),
            raster_points(inked.height, self.scale),
        );
        match self.spool.add_inked_page(inked, width, height, press) {
            Ok(()) => {
                self.in_press = self.in_press.saturating_add(1);
                let named = press
                    .intent
                    .condition
                    .clone()
                    .unwrap_or_else(|| "its output intent's press".to_owned());
                if !self.drawn_in_named.contains(&named) {
                    self.notes.push(format!(
                        "printing in the colourants of {named} as the page composited them, with \
                         nothing converted (ISO 32000-2 §11.4.7, §8.6.5.7)"
                    ));
                    self.drawn_in_named.push(named);
                }
            }
            Err(error) => self.leave_out(format!("page {number} did not print: {error}")),
        }
    }

    /// Each page's sheet, in points: what a job asks its paper by ([`Spool::sizes`]).
    #[must_use]
    pub fn sizes(&self) -> &[(f32, f32)] {
        self.spool.sizes()
    }

    /// How many pages the job holds.
    #[must_use]
    pub fn page_count(&self) -> usize {
        self.spool.page_count()
    }

    /// Turns each page to the paper the job goes on ([`Spool::lie_on`]).
    pub fn lie_on(&mut self, paper: PaperLies) {
        self.spool.lie_on(paper);
    }

    /// The job, finished.
    #[must_use]
    pub fn finish(self) -> Spooled {
        Spooled {
            bytes: self.spool.finish(),
            in_press: self.in_press,
            in_rgb: self.in_rgb,
            notes: self.notes,
        }
    }
}

/// Spools the pages of a print the core has granted, each drawn at the scale the grant's sheet
/// stated and added as [`SpoolingJob::add_sheet`] adds it.
///
/// `press_cmyk` is the printer's answer ([`crate::print_submission::Accepts::press_cmyk`]): where
/// it is true the core is told the job is onto the press (`viewer_core::Printing::OntoPress`, so a
/// page that states no blending space composites in it, ADR 9174) and a page drawn through a press
/// is converted into it; otherwise every page goes as the screen draws it.
///
/// A page the core will not hand over, or that will not draw, is left out and said: the same
/// sentences a toolkit's print says (trap 5).
#[must_use]
pub fn spool_granted(
    viewer: &mut viewer_core::Viewer,
    pages: impl IntoIterator<Item = usize>,
    scale: f32,
    press_cmyk: bool,
    rendering: Rendering,
) -> Spooled {
    let mut job = SpoolingJob::new(scale, press_cmyk, rendering);
    if press_cmyk {
        // Its only event is the damage a window repaints; this job draws from queries alone.
        let _ = viewer.handle(viewer_core::Command::Print(
            viewer_core::Printing::OntoPress,
        ));
    }
    for index in pages {
        let viewer_core::Answer::PrintPage(printed) =
            viewer.query(viewer_core::Query::PrintPage(index))
        else {
            job.not_given(index);
            continue;
        };
        let press = printed.press.clone();
        let sheet = if press_cmyk {
            crate::printing::PrintingPage::start_onto(printed, rendering)
        } else {
            crate::printing::PrintingPage::start(printed)
        }
        .finish();
        job.add_sheet(sheet, press.as_ref());
    }
    job.finish()
}

/// A raster's extent in points at `scale` pixels a point.
fn raster_points(pixels: u32, scale: f32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a raster's side is bounded by `viewer_core::MAX_PIXELS`, far inside f32's exact \
                  integers"
    )]
    let pixels = pixels as f32;
    pixels / scale
}

/// A size in points as §7.3.3 writes a real number: at most three decimal places, no exponent.
fn number(value: f32) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    text.to_owned()
}

#[cfg(test)]
pub(crate) mod tests;
