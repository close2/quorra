//! The fixtures the library's tests and `quorra-transform`'s tests that start the program both
//! build from, held once (ADR 5829).

#![expect(
    clippy::expect_used,
    reason = "test fixtures: a fixture that cannot be built must fail loudly"
)]

use std::fmt::Write as _;

use pdf_archive::{Flavour, Level, Target};
use pdf_archive_convert::{ArchivePlan, Authorisations};
use pdf_syntax::{Document, Limits};
use pdf_transform::tool::ToolOutputs;

/// The XMP identification packet each part requires of a conforming file.
///
/// ISO 19005-4 section 6.7.3 asks for `pdfaid:part` 4 and `pdfaid:rev`, the four-digit year of
/// the revision, with no conformance property for the plain profile; ISO 19005-2 section 6.6.4
/// asks for `pdfaid:part` 2 and `pdfaid:conformance`, one of A, B or U. The two parts differ in
/// this and in the header's version, which is why the fixture is built per target rather than
/// once.
pub(crate) fn identification(target: Target) -> String {
    let claim = match target.part() {
        pdf_archive::Part::Two => {
            "<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>"
        }
        pdf_archive::Part::Four => "<pdfaid:part>4</pdfaid:part>\n<pdfaid:rev>2020</pdfaid:rev>",
    };
    let mut packet = String::new();
    packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
    packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
    packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
    packet.push_str("<rdf:Description rdf:about=\"\" ");
    packet.push_str("xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\">\n");
    packet.push_str(claim);
    packet.push_str("\n</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
    packet
}

/// A document that conforms to PDF/A-4, with a place to put one violation.
///
/// Five objects: §7.7.2's catalog, §7.7.3's page tree, one page, its content stream and
/// §14.3.2's metadata stream. The header is §7.5.2's two lines — "The PDF file begins with the
/// 5 characters `%PDF-`" and the four bytes "whose codes are 128 or greater" — and the trailer
/// carries §14.4's `/ID`, which ISO 19005-4 section 6.1.3 requires.
#[derive(Debug)]
pub(crate) struct Conforming {
    /// The part and level the fixture is built to conform to.
    ///
    /// It decides the XMP identification packet and the header's version, and nothing else:
    /// every other entry below satisfies both parts.
    pub(crate) target: Target,
    /// Entries added to the catalog dictionary.
    pub(crate) catalog: String,
    /// Entries added to the page dictionary.
    pub(crate) page: String,
    /// The page's §7.8.3 resource dictionary, written between its angle brackets.
    ///
    /// Separate from [`Self::page`] because the page always states one — ISO 19005 section 6.2.2
    /// requires a content stream that references anything to have a resource dictionary
    /// explicitly associated with it — and a second `/Resources` appended after the first would
    /// be a duplicate key rather than an addition.
    pub(crate) resources: String,
    /// Objects 6 and up, each written as its body.
    pub(crate) objects: Vec<String>,
    /// The numbers of further page objects among [`Self::objects`], listed after the first page.
    ///
    /// Every page the fixture holds draws the one content stream, object 4.
    pub(crate) more_pages: Vec<usize>,
    /// Objects after those, each written as its body, for one that is not text.
    ///
    /// An embedded font program is bytes rather than a string, and splicing it into the built
    /// file afterwards would leave every cross-reference offset past it wrong. So it is a body
    /// like any other and the offsets are taken once, after everything is in place.
    pub(crate) binary_objects: Vec<Vec<u8>>,
    /// The page's content stream, dictionary and data.
    pub(crate) contents: Option<(String, Vec<u8>)>,
    /// What §14.3.2's metadata stream holds, and whether the catalog names it.
    pub(crate) metadata: Packet,
    /// The header line, where a test wants a wrong one.
    pub(crate) header: Option<&'static str>,
    /// §14.3.3's document information dictionary, written between its angle brackets.
    ///
    /// `None` is a trailer stating no `/Info` at all, which is what every other fixture wants:
    /// ISO 19005-4 section 6.1.3 forbids the entry, so a fixture carrying one is testing that
    /// rule rather than the rule it was written for.
    pub(crate) info: Option<String>,
}

/// What the fixture's §14.3.2 metadata stream holds.
///
/// Three cases rather than a string, because a conversion has to be tested against all three: the
/// packet that already conforms, a producer's packet claiming something else, and a catalog that
/// names no metadata stream at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Packet {
    /// The identification packet the fixture's own target requires.
    Identification,
    /// A packet the test wrote.
    Stated(String),
    /// The stream is written and the catalog does not name it, so the document states none.
    Unnamed,
}

impl Default for Conforming {
    /// PDF/A-4, which `doc/questions/A46` puts first.
    fn default() -> Self {
        Self {
            target: Target::Four(Flavour::Plain),
            catalog: String::new(),
            page: String::new(),
            resources: String::new(),
            objects: Vec::new(),
            more_pages: Vec::new(),
            binary_objects: Vec::new(),
            contents: None,
            header: None,
            metadata: Packet::Identification,
            info: None,
        }
    }
}

/// A content stream that names every resource a fixture declares.
///
/// **A document that declares a resource its content stream never names does not exercise the
/// requirement it was written for.** ISO 19005 section 6.2.2's last sentence exempts a named
/// resource nothing references, which the validator sees through `Examination`'s reachability
/// answer (ADR 1021 section 7) — so a fixture whose page drew nothing at all would not fail the
/// requirement it is about. Rather than a line in each, the builder draws what the fixture
/// declares: a fixture that states `contents`
/// itself is untouched, and one that states only `resources` gets the operators §8.2's Table 50
/// gives for selecting each kind.
///
/// The parse is a fixture's, not a reader's: it takes the name after each category's `<<` in the
/// order they appear, which is all the shapes in this file have. A category it does not know is
/// skipped rather than guessed at — a fixture needing one states its own `contents`.
pub(crate) fn draws(resources: &str) -> Vec<u8> {
    let mut drawn = String::new();
    for (category, operators) in [
        ("/XObject", ("q ", " Do Q\n")),
        ("/ExtGState", ("", " gs\n")),
        ("/ColorSpace", ("", " cs 0 sc\n")),
        ("/Font", ("BT ", " 12 Tf (a) Tj ET\n")),
    ] {
        let Some(after) = resources.split_once(category).map(|(_, after)| after) else {
            continue;
        };
        let Some(inside) = after.split_once("<<").map(|(_, inside)| inside) else {
            continue;
        };
        for name in inside
            .split_whitespace()
            .take_while(|word| *word != ">>")
            .filter(|word| word.starts_with('/'))
            .take(1)
        {
            drawn.push_str(operators.0);
            drawn.push_str(name);
            drawn.push_str(operators.1);
        }
    }
    drawn.into_bytes()
}

impl Conforming {
    /// The fixture built to a part 2 target, which needs its own identification and header.
    pub(crate) fn part_two() -> Self {
        Self {
            target: Target::Two(Level::B),
            header: Some("%PDF-1.7"),
            ..Self::default()
        }
    }

    /// The bytes.
    pub(crate) fn build(&self) -> Vec<u8> {
        let (content_dict, content_data) = self
            .contents
            .clone()
            .unwrap_or_else(|| (String::new(), draws(&self.resources)));
        let names_metadata = if self.metadata == Packet::Unnamed {
            ""
        } else {
            "/Metadata 5 0 R"
        };
        let mut bodies: Vec<Vec<u8>> = vec![
            format!(
                "<< /Type /Catalog /Pages 2 0 R {names_metadata} {} >>",
                self.catalog
            )
            .into_bytes(),
            format!(
                "<< /Type /Pages /Kids [3 0 R{}] /Count {} >>",
                self.more_pages
                    .iter()
                    .fold(String::new(), |mut kids, page| {
                        // Writing into a `String` cannot fail.
                        let _ = write!(kids, " {page} 0 R");
                        kids
                    }),
                self.more_pages.len().saturating_add(1)
            )
            .into_bytes(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << {} >> \
                 /Contents 4 0 R {} >>",
                self.resources, self.page
            )
            .into_bytes(),
            stream(
                &format!("{content_dict} /Length {}", content_data.len()),
                &content_data,
            ),
            {
                let packet = match &self.metadata {
                    Packet::Stated(packet) => packet.clone(),
                    Packet::Identification | Packet::Unnamed => identification(self.target),
                };
                stream(
                    &format!("/Type /Metadata /Subtype /XML /Length {}", packet.len()),
                    packet.as_bytes(),
                )
            },
        ];
        for object in &self.objects {
            bodies.push(object.clone().into_bytes());
        }
        bodies.extend(self.binary_objects.iter().cloned());
        // Last, so that every fixture naming an object by number goes on naming the same one.
        let info = self.info.as_ref().map(|entries| {
            bodies.push(format!("<< {entries} >>").into_bytes());
            bodies.len()
        });

        let mut out: Vec<u8> = Vec::new();
        out.extend_from_slice(self.header.unwrap_or("%PDF-2.0").as_bytes());
        out.extend_from_slice(b"\n%\xe2\xe3\xcf\xd3\n");
        let mut offsets = Vec::new();
        for (index, body) in bodies.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let start = out.len();
        let size = bodies.len().saturating_add(1);
        out.extend_from_slice(format!("xref\n0 {size}\n").as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for offset in &offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        // §14.4: the identifier is "[a] permanent identifier based on the contents of the
        // file at the time it was originally created". Any two equal strings satisfy the clause for
        // a file created here; what matters to these tests is that the entry is present.
        let identifier = "1D3A4B5C6D7E8F90A1B2C3D4E5F60718";
        let names_info = info.map_or_else(String::new, |at| format!("/Info {at} 0 R"));
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {size} /Root 1 0 R {names_info} \
                 /ID [<{identifier}> <{identifier}>] >>\n\
                 startxref\n{start}\n%%EOF\n"
            )
            .as_bytes(),
        );
        out
    }
}

/// One stream object's body: §7.3.8.1's dictionary, keyword, data and `endstream`.
pub(crate) fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dict} >>\nstream\n").into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

/// Opens a converted file and holds it to the target again, independently of the verb.
pub(crate) fn holds(bytes: &[u8], target: Target) -> pdf_archive::Report {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT)
        .expect("a converted document opens");
    pdf_archive::check(&document, target)
}

/// A page that paints in `DeviceCMYK`: §8.6.8's `k`, the operator only a CMYK profile licenses.
pub(crate) fn paints_in_device_cmyk() -> (String, Vec<u8>) {
    (String::new(), b"0 0 0 1 k 0 0 10 10 re f".to_vec())
}

/// A PDF/A-4 document carrying one attachment that is not a PDF.
///
/// Object 6 is §7.11.3's file specification and object 7 its §7.11.4 embedded file stream; the
/// catalog names it in both §7.11.4's `/EmbeddedFiles` tree and §14.13's `/AF` array. Everything
/// ISO 19005-4 section 6.9 asks of the specification is stated, so the **one** requirement this
/// document fails is that the embedded file itself conform to a part of ISO 19005 — which is
/// exactly the site `doc/pdf-a-mitigations.md` section 11 makes `derive`'s flagship.
pub(crate) fn a_part_four_document_with_an_attachment(subtype: Option<&str>) -> Vec<u8> {
    let data = b"name,amount\ninvoice,1\n";
    let filespec = "<< /Type /Filespec /F (rows.csv) /UF (rows.csv) /AFRelationship /Data \
                    /EF << /F 7 0 R >> >>"
        .to_owned();
    let stated = subtype.map_or_else(String::new, |name| format!(" /Subtype /{name}"));
    let embedded = stream(
        &format!(
            "/Type /EmbeddedFile{stated} /Params << /Size {} >> /Length {}",
            data.len(),
            data.len()
        ),
        data,
    );
    Conforming {
        catalog: "/Names << /EmbeddedFiles << /Names [(rows.csv) 6 0 R] >> >> /AF [6 0 R]"
            .to_owned(),
        objects: vec![filespec, String::from_utf8(embedded).expect("ascii")],
        ..Conforming::default()
    }
    .build()
}

/// A stand-in for a real converter, shipped by this test as a shell script.
///
/// **Said plainly, because `CLAUDE.md` principle 1 asks it**: nothing on the machine this suite
/// runs on turns a CSV into a PDF/A, so the program exercised end to end here is one this test
/// writes. What it proves is everything the seam owes — the request is built from the document,
/// the caller runs it, the bytes come back, the media type the tool promised is checked, the
/// attachment in the output is what the tool made, and the report and the packet say so. What it
/// does not prove is that `soffice` works, which is not this project's to prove.
///
/// The script reads the attachment on standard input, as `doc/rfc/0007` section 4.1 requires of
/// document-derived bytes, and writes the PDF it converts to on standard output.
pub(crate) fn a_stand_in_converter(at: &std::path::Path, produces: &[u8]) -> std::path::PathBuf {
    let script = at.join("convert");
    std::fs::write(at.join("convert.pdf"), produces).expect("the recorded output");
    std::fs::write(
        &script,
        "#!/bin/sh\n# A stand-in converter: read the attachment, write the PDF it becomes.\n\
         cat > /dev/null\ncat \"$0.pdf\"\n",
    )
    .expect("the script");
    script
}

/// A configuration naming one `derive` site and the tool it runs, as an operator would write it.
pub(crate) fn a_derive_configuration(site: &str, script: &std::path::Path) -> String {
    format!(
        "[site.{site:?}]\nremedy = \"derive\"\ntool = \"stand-in\"\non-failure = \"stop\"\n\n\
         [tool.stand-in]\nprogram = \"/bin/sh\"\nargs = [{:?}]\nexpects = \"application/pdf\"\n\
         timeout = \"30s\"\noutput-limit = \"16MiB\"\n",
        script.to_string_lossy()
    )
}

/// An archive plan carrying a configuration's derivations, supplies and preservations.
pub(crate) fn plan_from(text: &str, target: Target) -> ArchivePlan {
    let config = pdf_archive_convert::Configuration::read(text, target).expect("it reads");
    ArchivePlan {
        source: 0,
        names: "out.pdf".parse().expect("a pattern"),
        target,
        authorised: Authorisations::default(),
        profile: None,
        press: None,
        substitute_fonts: true,
        supplied_fonts: std::collections::BTreeMap::new(),
        cjk_pack: None,
        lgc_pack: None,
        departures: Vec::new(),
        claim_conformance: false,
        forms: config.form_answers(target),
        derivations: config.derivations(target),
        supplies: config.supplies(target),
        preservations: config.preservations(target),
        annotation_flags: config.annotation_flags,
        stopped: config.stopped(target),
        resolutions: config.resolutions(target),
        tool_outputs: ToolOutputs::new(),
        external_data: std::collections::BTreeMap::new(),
        clock: pdf_archive_convert::Clock::System,
        source_modified: None,
        envelope: None,
    }
}

/// A PDF/A-4 document whose one form `XObject` keeps its data at a URL.
///
/// §7.11.5 makes `/FS` `/URL` the one file system PDF defines, under which `/F` "is not a file
/// specification string, but a uniform resource locator". Nothing in this program fetches one,
/// which is why it is the case a declared tool answers.
pub(crate) fn a_document_whose_stream_names_a_url(url: &str, metadata: Packet) -> Vec<u8> {
    let outside = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << >> /F 7 0 R /Length 0",
        b"",
    );
    Conforming {
        resources: "/XObject << /Fm0 6 0 R >>".to_owned(),
        objects: vec![
            String::from_utf8(outside).expect("ascii"),
            format!("<< /Type /Filespec /FS /URL /F ({url}) >>"),
        ],
        metadata,
        ..Conforming::default()
    }
    .build()
}

/// A configuration answering the external-data site with a fetching tool.
pub(crate) fn a_resolve_configuration(program: &str, args: &str) -> String {
    format!(
        "[site.\"file-structure/no-external-stream-data\"]\nremedy = \"preserve\"\n\
         tool = \"fetch\"\non-failure = \"stop\"\n\n\
         [tool.fetch]\nprogram = {program:?}\nargs = [{args}]\n\
         expects = \"application/octet-stream\"\ntimeout = \"30s\"\noutput-limit = \"16MiB\"\n"
    )
}

/// The shipped press profile, standing in for the one an operator supplies for their press.
pub(crate) const PRESS: &[u8] = include_bytes!("../../../../data/icc/GRACoL2006_Coated1v2.icc");

/// A page, counted from zero, as this reader draws it, in the eight bits of a channel a window shows. The
/// output states an intent the source did not, and a colour through it may end a rounding apart.
pub(crate) fn shown_page(bytes: &[u8], index: usize) -> Vec<u8> {
    use pdf_render::Rasterizer as _;
    let document = Document::open(bytes).expect("it opens");
    let page = pdf_model::Pages::new(&document)
        .get(index)
        .expect("the page exists");
    let list = pdf_model::interpret(&document, &page).display_list;
    let target = pdf_render::TargetSpec::for_page(&list, 1.0, 16 << 20).expect("a target");
    render_cpu::CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("a raster")
        .data
}

/// [`shown_page`] for the first page.
pub(crate) fn shown(bytes: &[u8]) -> Vec<u8> {
    shown_page(bytes, 0)
}

/// The subtype of each annotation of the first page, in order.
pub(crate) fn annotation_subtypes(bytes: &[u8]) -> Vec<String> {
    let document = Document::open(bytes).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    let listed = pdf_model::page_annots(&document, &page.dict);
    let listed = listed.as_array().map(<[_]>::to_vec).unwrap_or_default();
    listed
        .iter()
        .filter_map(|annotation| {
            let annotation = document.resolve(annotation);
            let subtype = document.get_key(annotation.as_dict()?, "Subtype");
            Some(subtype.as_name()?.as_str()?.to_owned())
        })
        .collect()
}
