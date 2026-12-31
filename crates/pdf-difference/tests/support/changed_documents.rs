//! Signed documents, each changed in one stated way after it was signed.
//!
//! The forty of `doc/products/signature-layer.md`'s experiments, made here from nothing at every
//! run: no file of anybody's is among them, every name is made up, and the signatures are Ed25519
//! under keys written below, so the bytes are the same each time. [`Sample::how`] says what was
//! done, and what a comparison should find follows from that and from where [`agreement`] puts its
//! lines — never from what the finder answers.
//!
//! What is another than in the trial: a scan is a small raster of grey samples, not a JPEG, and
//! *compressed again* means that every sample moved by at most two steps. [`stored_with_loss`] does to
//! a finer one what a JPEG's own arithmetic does.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::allow_attributes,
    clippy::expect_used,
    reason = "every number and every text here is written in this file"
)]

use std::fmt::Write as _;

use ed25519_dalek::{Signer as _, SigningKey};
use pdf_signature::cms::Digest;

/// One document.
pub(crate) struct Sample {
    /// Its number and name in the design.
    pub(crate) name: &'static str,
    /// What was done to make it, in order.
    pub(crate) how: &'static str,
    /// The file.
    pub(crate) bytes: Vec<u8>,
}

/// A page's object, its content and what hangs on it.
#[derive(Clone)]
struct Sheet {
    number: u32,
    contents: u32,
    annotations: Vec<u32>,
    /// Entries of its resources beside its fonts.
    resources: String,
}

/// A file written one update after another.
#[derive(Clone)]
struct File {
    bytes: Vec<u8>,
    /// Where its last cross-reference section stands.
    section: usize,
    /// The number the next new object gets.
    next: u32,
    sheets: Vec<Sheet>,
    fields: Vec<u32>,
    /// Entries of the catalog beside its pages and its form.
    catalog: String,
    information: Option<u32>,
}

const CATALOG: u32 = 1;
const TREE: u32 = 2;
const FONT: u32 = 3;
const BOLD: u32 = 4;
const FORM: u32 = 5;
/// The first object a sample's own content may use.
const FIRST: u32 = 6;

fn stream(entries: &str, data: &[u8]) -> Vec<u8> {
    let mut object = format!("<< /Length {} {entries} >>\nstream\n", data.len()).into_bytes();
    object.extend_from_slice(data);
    object.extend_from_slice(b"\nendstream");
    object
}

/// A form `XObject` as wide and high as stated, with the page's plain font.
fn drawing(width: u32, height: u32, data: &str) -> Vec<u8> {
    stream(
        &format!(
            "/Type /XObject /Subtype /Form /BBox [0 0 {width} {height}] \
             /Resources << /Font << /F {FONT} 0 R /B {BOLD} 0 R >> >>"
        ),
        data.as_bytes(),
    )
}

/// The members of an array of references.
fn references(numbers: impl Iterator<Item = u32>) -> String {
    numbers.fold(String::new(), |mut out, number| {
        let _ = write!(out, "{number} 0 R ");
        out
    })
}

impl File {
    /// Pages with `contents`, each with `resources`, and `objects` from [`FIRST`] on.
    fn new(contents: &[String], resources: &str, objects: &[Vec<u8>], catalog: &str) -> Self {
        let mut next = FIRST;
        let mut number = || {
            let one = next;
            next += 1;
            one
        };
        let extras: Vec<u32> = objects.iter().map(|_| number()).collect();
        let sheets: Vec<Sheet> = contents
            .iter()
            .map(|_| Sheet {
                number: number(),
                contents: number(),
                annotations: Vec::new(),
                resources: resources.to_owned(),
            })
            .collect();
        let mut file = Self {
            bytes: b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec(),
            section: 0,
            next,
            sheets,
            fields: Vec::new(),
            catalog: catalog.to_owned(),
            information: None,
        };
        let font = |name: &str| {
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{name} /Encoding /WinAnsiEncoding >>"
            )
            .into_bytes()
        };
        let mut written = vec![
            (CATALOG, file.catalog_object()),
            (TREE, file.tree()),
            (FONT, font("Helvetica")),
            (BOLD, font("Helvetica-Bold")),
            (FORM, file.form()),
        ];
        written.extend(extras.into_iter().zip(objects.iter().cloned()));
        for (at, content) in contents.iter().enumerate() {
            written.push((file.sheets[at].number, file.page(at)));
            written.push((file.sheets[at].contents, stream("", content.as_bytes())));
        }
        file.append(&written);
        file
    }

    fn catalog_object(&self) -> Vec<u8> {
        format!(
            "<< /Type /Catalog /Pages {TREE} 0 R /AcroForm {FORM} 0 R {} >>",
            self.catalog
        )
        .into_bytes()
    }

    fn tree(&self) -> Vec<u8> {
        let kids = references(self.sheets.iter().map(|sheet| sheet.number));
        format!(
            "<< /Type /Pages /Kids [{kids}] /Count {} >>",
            self.sheets.len()
        )
        .into_bytes()
    }

    fn form(&self) -> Vec<u8> {
        let fields = references(self.fields.iter().copied());
        format!(
            "<< /Fields [{fields}] /SigFlags 3 /DR << /Font << /F {FONT} 0 R >> >> /DA (/F 11 Tf 0 g) >>"
        )
        .into_bytes()
    }

    fn page(&self, at: usize) -> Vec<u8> {
        let sheet = &self.sheets[at];
        let annotations = references(sheet.annotations.iter().copied());
        format!(
            "<< /Type /Page /Parent {TREE} 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F {FONT} 0 R \
             /B {BOLD} 0 R >> {} >> /Contents {} 0 R /Annots [{annotations}] >>",
            sheet.resources, sheet.contents
        )
        .into_bytes()
    }

    fn number(&mut self) -> u32 {
        let one = self.next;
        self.next += 1;
        one
    }

    /// Appends `objects` as one update (ISO 32000-2 §7.5.6): the objects, a cross-reference section
    /// that names them, and a trailer that names the section before.
    fn append(&mut self, objects: &[(u32, Vec<u8>)]) {
        let is_first = self.section == 0;
        let mut entries = Vec::new();
        for (number, object) in objects {
            entries.push((*number, self.bytes.len()));
            self.bytes
                .extend_from_slice(format!("{number} 0 obj\n").as_bytes());
            self.bytes.extend_from_slice(object);
            self.bytes.extend_from_slice(b"\nendobj\n");
        }
        entries.sort_unstable();
        let section = self.bytes.len();
        let mut table = String::from("xref\n");
        if is_first {
            table.push_str("0 1\n0000000000 65535 f \n");
        }
        for (number, at) in entries {
            let _ = write!(table, "{number} 1\n{at:010} 00000 n \n");
        }
        let before = if is_first {
            String::new()
        } else {
            format!("/Prev {}", self.section)
        };
        let information = self
            .information
            .map_or_else(String::new, |number| format!("/Info {number} 0 R"));
        let id = "11".repeat(16);
        let _ = write!(
            table,
            "trailer\n<< /Size {} /Root {CATALOG} 0 R {information} /ID [<{id}> <{id}>] {before} >>\nstartxref\n{section}\n%%EOF\n",
            self.next
        );
        self.bytes.extend_from_slice(table.as_bytes());
        self.section = section;
    }

    /// Gives page `at` another content, as a new object the page names.
    fn say(&mut self, at: usize, content: &str) {
        let number = self.number();
        self.sheets[at].contents = number;
        self.append(&[
            (number, stream("", content.as_bytes())),
            (self.sheets[at].number, self.page(at)),
        ]);
    }

    /// Puts an annotation with `entries` and the look `picture` on page one.
    fn annotate(&mut self, entries: &str, [x0, y0, x1, y1]: [u32; 4], picture: &str) {
        let (annotation, look) = (self.number(), self.number());
        self.sheets[0].annotations.push(annotation);
        self.append(&[
            (
                annotation,
                format!(
                    "<< /Type /Annot {entries} /Rect [{x0} {y0} {x1} {y1}] /F 4 /AP << /N {look} 0 R >> >>"
                )
                .into_bytes(),
            ),
            (look, drawing(x1 - x0, y1 - y0, picture)),
            (self.sheets[0].number, self.page(0)),
        ]);
    }

    /// Signs the file as it stands, by an update that adds the field, its box on page one and the
    /// signature, whose digest is taken over everything but its own value (§12.8.1).
    fn sign(&mut self, by: &Person, signing: &Signing) {
        /// Room for the signature's value, in hexadecimal digits.
        const ROOM: usize = 2400;
        let (field, value, look) = (self.number(), self.number(), self.number());
        self.fields.push(field);
        self.sheets[0].annotations.push(field);
        let [x0, y0, x1, y1] = signing.place;
        let transform = if signing.certifies {
            let _ = write!(self.catalog, " /Perms << /DocMDP {value} 0 R >>");
            "/Reference [<< /Type /SigRef /TransformMethod /DocMDP /TransformParams \
             << /Type /TransformParams /P 2 /V /1.2 >> >>]"
        } else {
            ""
        };
        let range = format!("/ByteRange [0 {:010} {:010} {:010}]", 0, 0, 0);
        let mut objects = vec![
            (
                value,
                format!(
                    "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached {range} \
                     /M (D:20261228090000Z) {transform} /Contents <{}> >>",
                    "0".repeat(ROOM)
                )
                .into_bytes(),
            ),
            (
                field,
                format!(
                    "<< /Type /Annot /Subtype /Widget /FT /Sig /T ({}) /V {value} 0 R /F 132 /P {} 0 R \
                     /Rect [{x0} {y0} {x1} {y1}] /AP << /N {look} 0 R >> >>",
                    signing.field, self.sheets[0].number
                )
                .into_bytes(),
            ),
            (look, drawing(x1 - x0, y1 - y0, &signing.look)),
            (self.sheets[0].number, self.page(0)),
            (FORM, self.form()),
        ];
        if signing.certifies {
            objects.push((CATALOG, self.catalog_object()));
        }
        let from = self.bytes.len();
        self.append(&objects);
        let find = |bytes: &[u8], what: &str| {
            from + bytes[from..]
                .windows(what.len())
                .position(|window| window == what.as_bytes())
                .expect("this function wrote it")
        };
        let hole = find(&self.bytes, "/Contents <") + "/Contents ".len();
        let after = hole + ROOM + 2;
        let stated = format!(
            "/ByteRange [0 {hole:010} {after:010} {:010}]",
            self.bytes.len() - after
        );
        let at = find(&self.bytes, "/ByteRange [");
        self.bytes[at..at + stated.len()].copy_from_slice(stated.as_bytes());
        let cms = by.cms(&[&self.bytes[..hole], &self.bytes[after..]]);
        let mut digits = String::new();
        for octet in cms {
            let _ = write!(digits, "{octet:02x}");
        }
        assert!(
            digits.len() <= ROOM,
            "the room is for {} digits",
            digits.len()
        );
        self.bytes[hole + 1..=hole + digits.len()].copy_from_slice(digits.as_bytes());
    }
}

/// How somebody signs.
struct Signing {
    field: &'static str,
    place: [u32; 4],
    look: String,
    certifies: bool,
}

const OWNERS_BOX: [u32; 4] = [72, 330, 285, 390];
const TENANTS_BOX: [u32; 4] = [310, 330, 523, 390];

fn owner() -> Signing {
    Signing {
        field: "Owner",
        place: OWNERS_BOX,
        look: frame("Anna", "Berg", "Digitally signed by", 0, 0),
        certifies: false,
    }
}

fn tenant() -> Signing {
    Signing {
        field: "Tenant",
        place: TENANTS_BOX,
        look: frame("Jonas", "Vale", "Digitally signed by", 0, 0),
        certifies: false,
    }
}

/// Somebody with a key and a certificate they made themselves.
struct Person {
    name: &'static str,
    seed: [u8; 32],
}

const ANNA: Person = Person {
    name: "Anna Berg",
    seed: [1; 32],
};
const JONAS: Person = Person {
    name: "Jonas Vale",
    seed: [2; 32],
};
/// Another person who says they are Anna Berg.
const NOBODY_KNOWN: Person = Person {
    name: "Anna Berg",
    seed: [3; 32],
};

/// X.690's tag, length and contents.
fn der(tag: u8, contents: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    match u8::try_from(contents.len()) {
        Ok(short @ 0..0x80) => out.push(short),
        Ok(one) => out.extend([0x81, one]),
        Err(_) => {
            out.push(0x82);
            out.extend(
                u16::try_from(contents.len())
                    .expect("nothing here is longer")
                    .to_be_bytes(),
            );
        }
    }
    out.extend_from_slice(contents);
    out
}

/// The certificates of Anna Berg and Jonas Vale, for a reader who trusts both; not that of the other
/// person who says they are Anna Berg.
#[allow(dead_code, reason = "for the window's tests, which ask who signed")]
pub(crate) fn certificates() -> [Vec<u8>; 2] {
    [ANNA, JONAS].map(|person| person.certificate())
}

/// RFC 8410's Ed25519.
const ED25519: &[u8] = &[0x2b, 0x65, 0x70];

/// An algorithm's identifier, without parameters.
fn algorithm(oid: &[u8]) -> Vec<u8> {
    der(0x30, &der(0x06, oid))
}

impl Person {
    /// The one name in it, as X.501 writes a name.
    fn distinguished_name(&self) -> Vec<u8> {
        const COMMON_NAME: &[u8] = &[0x55, 0x04, 0x03];
        der(
            0x30,
            &der(
                0x31,
                &der(
                    0x30,
                    &[der(0x06, COMMON_NAME), der(0x0c, self.name.as_bytes())].concat(),
                ),
            ),
        )
    }

    fn serial(&self) -> Vec<u8> {
        der(0x02, &[self.seed[0]])
    }

    /// RFC 5280's certificate, made by its own holder.
    fn certificate(&self) -> Vec<u8> {
        let key = SigningKey::from_bytes(&self.seed);
        let name = self.distinguished_name();
        let bits = |octets: &[u8]| der(0x03, &[&[0], octets].concat());
        let certificate = [
            der(0xa0, &der(0x02, &[2])),
            self.serial(),
            algorithm(ED25519),
            name.clone(),
            der(
                0x30,
                &[der(0x17, b"260101000000Z"), der(0x17, b"360101000000Z")].concat(),
            ),
            name,
            der(
                0x30,
                &[algorithm(ED25519), bits(key.verifying_key().as_bytes())].concat(),
            ),
        ]
        .concat();
        let certificate = der(0x30, &certificate);
        der(
            0x30,
            &[
                certificate.clone(),
                algorithm(ED25519),
                bits(&key.sign(&certificate).to_bytes()),
            ]
            .concat(),
        )
    }

    /// RFC 5652's `SignedData` over the octets of `ranges`, detached, with RFC 8419's Ed25519 and
    /// the SHA-512 that names beside it.
    fn cms(&self, ranges: &[&[u8]]) -> Vec<u8> {
        const SIGNED_DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02];
        const DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x01];
        const CONTENT_TYPE: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x03];
        const MESSAGE_DIGEST: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x04];
        const SHA512: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x03];
        let key = SigningKey::from_bytes(&self.seed);
        let attribute =
            |oid: &[u8], value: Vec<u8>| der(0x30, &[der(0x06, oid), der(0x31, &value)].concat());
        let attributes = [
            attribute(CONTENT_TYPE, der(0x06, DATA)),
            attribute(MESSAGE_DIGEST, der(0x04, &Digest::Sha512.compute(ranges))),
        ]
        .concat();
        let signature = key.sign(&der(0x31, &attributes)).to_bytes();
        let signer = der(
            0x30,
            &[
                der(0x02, &[1]),
                der(0x30, &[self.distinguished_name(), self.serial()].concat()),
                algorithm(SHA512),
                der(0xa0, &attributes),
                algorithm(ED25519),
                der(0x04, &signature),
            ]
            .concat(),
        );
        let content = der(
            0x30,
            &[
                der(0x02, &[1]),
                der(0x31, &algorithm(SHA512)),
                algorithm(DATA),
                der(0xa0, &self.certificate()),
                der(0x31, &signer),
            ]
            .concat(),
        );
        der(
            0x30,
            &[der(0x06, SIGNED_DATA), der(0xa0, &content)].concat(),
        )
    }
}

fn line(x: u32, y: u32, text: &str, font: &str, size: u32) -> String {
    format!("BT /{font} {size} Tf {x} {y} Td ({text}) Tj ET\n")
}

/// The agreement every sample but the scans and the long ones is about: a title, nine lines, and a
/// table whose rent stands at (420, 499) in 11-point Helvetica.
fn agreement(price: &str, days: &str) -> String {
    let body = [
        "This agreement is made between Example Ltd \\(the owner\\), represented by Anna Berg, and",
        "Sample Studio \\(the tenant\\), represented by Jonas Vale. It is a test document and binds nobody.",
        "",
        "1. The owner lets the workshop at 12 Test Street to the tenant from 1 January 2027 on.",
        "2. The rent is due on the first working day of each month, by transfer.",
        &format!(
            "3. Either side may end this agreement in writing, {days} days before the end of a month."
        ),
        "4. The tenant keeps the rooms in the state in which they were handed over.",
        "5. Tools that belong to the owner stay in the workshop and are listed in the annex.",
        "6. Changes to this agreement need the signature of both sides.",
    ];
    let mut content = line(72, 770, "Agreement on the hire of a workshop", "B", 20);
    let mut y = 735;
    for text in body {
        if !text.is_empty() {
            content += &line(72, y, text, "F", 11);
        }
        y -= 19;
    }
    content += "0.92 g 72 515 451 24 re f 0 g 0.5 w 72 467 451 72 re S\n";
    content += "72 515 m 523 515 l S 72 491 m 523 491 l S\n";
    for (x, y, text, font) in [
        (80, 523, "What", "B"),
        (420, 523, "Euro a month", "B"),
        (80, 499, "Rent of the workshop", "F"),
        (420, 499, price, "F"),
        (80, 475, "Heating and water", "F"),
        (420, 475, "45", "F"),
    ] {
        content += &line(x, y, text, font, 11);
    }
    content += &line(72, 400, "Signed for the owner", "F", 9);
    content += &line(310, 400, "Signed for the tenant", "F", 9);
    content
}

/// The look of a signature's box that common programs draw, with its lower left corner at (x, y).
fn frame(first: &str, last: &str, phrase: &str, x: u32, y: u32) -> String {
    let mut look = format!("q 1 0 0 1 {x} {y} cm 0.6 G 0.7 w 0.5 0.5 212 59 re S 0 g\n");
    look += &line(8, 34, first, "F", 19);
    look += &line(8, 12, last, "F", 19);
    look += &line(108, 44, phrase, "F", 7);
    look += &line(108, 35, &format!("{first} {last}"), "F", 7);
    look += &line(108, 17, "Date: 2026.12.28", "F", 7);
    look + "Q\n"
}

/// The same page as another program would set it: every line placed by a matrix and shown in two
/// pieces, inside a transformation that does nothing.
fn set_anew(content: &str) -> String {
    let mut out = String::from("q 1 0 0 1 0 0 cm\n");
    for text in content.lines() {
        let parts = text
            .strip_prefix("BT /")
            .and_then(|rest| rest.split_once(" Td ("))
            .and_then(|(set, shown)| Some((set, shown.strip_suffix(") Tj ET")?)));
        let Some((set, shown)) = parts else {
            let _ = writeln!(out, "{text}");
            continue;
        };
        let words: Vec<&str> = set.split(' ').collect();
        let [font, size, _, x, y] = words[..] else {
            unreachable!("`line` wrote it")
        };
        let (head, tail) = shown.split_at(shown.len().min(2));
        let _ = writeln!(
            out,
            "BT 1 0 0 1 {x}.0 {y}.0 Tm /{font} {size}.0 Tf [({head}) 0 ({tail})] TJ ET"
        );
    }
    out + "Q"
}

const SCAN: (usize, usize) = (298, 421);

/// A scan of a receipt: grey samples with noise, and its amount written in strokes six samples
/// thick. The digits stand at rows 100 to 130, each 16 columns wide, the first from column 100 on.
fn scan(amount: &str, disturbed: bool, with_a_signature: bool) -> Vec<u8> {
    let (width, height) = SCAN;
    let mut state = 0x02f6_e2b1_u32;
    let mut noise = |most: u8| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        u8::try_from(state >> 24).expect("eight bits") % most
    };
    let mut samples: Vec<u8> = (0..width * height).map(|_| 236 + noise(8)).collect();
    let mut ink = |x0: usize, y0: usize, across: usize, down: usize| {
        for y in y0..y0 + down {
            for x in x0..x0 + across {
                samples[y * width + x] = 40;
            }
        }
    };
    ink(30, 40, 200, 6);
    ink(30, 60, 160, 4);
    for (at, digit) in amount.chars().enumerate() {
        let x = 100 + at * 24;
        // The seven strokes of a clock's digit: top, both sides above, middle, both below, foot.
        let strokes = match digit {
            '0' => [true, true, true, false, true, true, true],
            '1' => [false, false, true, false, false, true, false],
            '9' => [true, true, true, true, false, true, true],
            _ => unreachable!("the samples state these three"),
        };
        let shapes = [
            (0, 0, 16, 4),
            (0, 0, 4, 16),
            (12, 0, 4, 16),
            (0, 13, 16, 4),
            (0, 14, 4, 16),
            (12, 14, 4, 16),
            (0, 26, 16, 4),
        ];
        for ((left, top, across, down), _) in shapes.into_iter().zip(strokes).filter(|(_, on)| *on)
        {
            ink(x + left, 100 + top, across, down);
        }
    }
    if with_a_signature {
        for step in 0..60 {
            ink(60 + step * 2, 200 + (step * 7) % 23, 3, 3);
        }
    }
    if disturbed {
        for sample in &mut samples {
            *sample = sample.saturating_add(noise(3)).saturating_sub(1);
        }
    }
    samples
}

fn scan_object(samples: &[u8]) -> Vec<u8> {
    grey(SCAN, samples)
}

fn grey((width, height): (usize, usize), samples: &[u8]) -> Vec<u8> {
    stream(
        &format!(
            "/Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceGray \
             /BitsPerComponent 8"
        ),
        samples,
    )
}

/// A strip of a receipt as an office scanner makes it, 150 samples to an inch, with its amount in
/// ten-point figures: 480 by 160 samples, and the digits at rows 80 to 95, each 8 columns wide, the
/// first from column 200 on. Four rows of other figures stand around it.
const STRIP: (usize, usize) = (480, 160);

fn strip(amount: &str) -> Vec<u8> {
    let (width, height) = STRIP;
    let mut state = 0x02f6_e2b1_u32;
    let mut samples: Vec<u8> = (0..width * height)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            236 + u8::try_from(state >> 24).expect("eight bits") % 8
        })
        .collect();
    let mut write = |figures: &str, x0: usize, y0: usize| {
        for (at, digit) in figures.chars().enumerate() {
            let strokes = match digit {
                '0' => [true, true, true, false, true, true, true],
                '1' => [false, false, true, false, false, true, false],
                '9' => [true, true, true, true, false, true, true],
                _ => unreachable!("the samples state these three"),
            };
            let shapes = [
                (0, 0, 8, 2),
                (0, 0, 2, 8),
                (6, 0, 2, 8),
                (0, 6, 8, 2),
                (0, 7, 2, 8),
                (6, 7, 2, 8),
                (0, 13, 8, 2),
            ];
            for ((left, top, across, down), _) in
                shapes.into_iter().zip(strokes).filter(|(_, on)| *on)
            {
                for y in y0 + top..y0 + top + down {
                    for x in x0 + at * 11 + left..x0 + at * 11 + left + across {
                        samples[y * width + x] = 40;
                    }
                }
            }
        }
    };
    for row in [20, 50, 110, 140] {
        write("1090190019109100910019", 20, row);
    }
    write(amount, 200, 80);
    samples
}

/// What a JPEG of quality 45 makes of `samples`: eight by eight of them at a time as the weights of
/// 64 waves, each weight rounded to a multiple of the step ITU-T T.81's annex K proposes for it in
/// lightness, times 50 / 45, and the waves added up again.
fn stored_with_loss(samples: &[u8]) -> Vec<u8> {
    const STEPS: [u8; 64] = [
        16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69,
        56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81,
        104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
    ];
    let (width, height) = STRIP;
    let wave = |at: usize, how_often: usize| {
        let turns = f64::from(u8::try_from((2 * at + 1) * how_often).expect("under 106")) / 32.0;
        let scale = if how_often == 0 { 0.125_f64 } else { 0.25 };
        scale.sqrt() * (turns * std::f64::consts::TAU).cos()
    };
    let mut stored = vec![0; samples.len()];
    for block in 0..(width / 8) * (height / 8) {
        let (x0, y0) = (block % (width / 8) * 8, block / (width / 8) * 8);
        let mut sums = [0.0_f64; 64];
        for (weight, step) in STEPS.into_iter().enumerate() {
            let wave_at = |at: usize| wave(at % 8, weight % 8) * wave(at / 8, weight / 8);
            let step = f64::from(step) * 50.0 / 45.0;
            let amount: f64 = (0..64)
                .map(|at| {
                    let sample = samples[(y0 + at / 8) * width + x0 + at % 8];
                    (f64::from(sample) - 128.0) * wave_at(at)
                })
                .sum();
            let kept = (amount / step).round() * step;
            for (at, sum) in sums.iter_mut().enumerate() {
                *sum += kept * wave_at(at);
            }
        }
        for (at, sum) in sums.into_iter().enumerate() {
            let light = (sum + 128.0).round().clamp(0.0, 255.0);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "rounded and held between nothing and 255 in the line above"
            )]
            let light = light as u8;
            stored[(y0 + at / 8) * width + x0 + at % 8] = light;
        }
    }
    stored
}

const SCAN_ON_THE_PAGE: &str = "q 595 0 0 842 0 0 cm /I Do Q";

fn scanned(samples: &[u8]) -> File {
    File::new(
        &[SCAN_ON_THE_PAGE.to_owned()],
        &format!("/XObject << /I {FIRST} 0 R >>"),
        &[scan_object(samples)],
        "",
    )
}

fn plain(content: &str) -> File {
    File::new(&[content.to_owned()], "", &[], "")
}

/// Pages of forty-five lines, each with an amount.
fn long(pages: usize, changed: Option<(usize, usize)>) -> Vec<String> {
    (0..pages)
        .map(|page| {
            (0..45)
                .map(|row| {
                    let plus = if changed == Some((page, row)) { 8 } else { 0 };
                    let amount = (page * 37 + row * 11) % 900 + 100 + plus;
                    line(
                        72,
                        780 - 15 * u32::try_from(row).expect("forty-five"),
                        &format!(
                            "Page {}, line {}: the amount in this row is {amount} euro.",
                            page + 1,
                            row + 1
                        ),
                        "F",
                        10,
                    )
                })
                .collect()
        })
        .collect()
}

/// The page and the line of [`long`] whose amount 32 changes.
pub(crate) const CHANGED_LINE: (usize, usize) = (733, 20);

/// The four steps most samples take: the agreement, signed by Anna Berg and then by Jonas Vale.
fn both_signed(mut file: File) -> File {
    file.sign(&ANNA, &owner());
    file.sign(&JONAS, &tenant());
    file
}

const FIELD_BOX: [u32; 4] = [80, 430, 300, 448];

/// The agreement with a field for an account number in it.
fn with_a_field(value: &str) -> File {
    let mut file = plain(&agreement("100", "30"));
    file.fields.push(file.next);
    file.annotate(
        &format!("/Subtype /Widget /FT /Tx /T (IBAN) /V ({value}) /DA (/F 11 Tf 0 g)"),
        FIELD_BOX,
        &shown_value(value),
    );
    file.append(&[(FORM, file.form())]);
    file
}

fn shown_value(value: &str) -> String {
    format!("/Tx BMC q BT /F 11 Tf 2 5 Td ({value}) Tj ET Q EMC")
}

/// Writes the field of [`with_a_field`] again: its value, and its look where `look` is given.
fn fill(file: &mut File, value: &str, look: Option<&str>) {
    let field = file.fields[0];
    // `annotate` numbers the look after its annotation.
    let mut picture = field + 1;
    let mut objects = Vec::new();
    if let Some(look) = look {
        picture = file.number();
        objects.push((picture, drawing(220, 18, &shown_value(look))));
    }
    let [x0, y0, x1, y1] = FIELD_BOX;
    objects.push((
        field,
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (IBAN) /V ({value}) /DA (/F 11 Tf 0 g) \
             /Rect [{x0} {y0} {x1} {y1}] /F 4 /AP << /N {picture} 0 R >> >>"
        )
        .into_bytes(),
    ));
    file.append(&objects);
}

/// `bytes` with the first `from` written over with `to`, of the same length.
fn altered(mut bytes: Vec<u8>, from: &str, to: &str) -> Vec<u8> {
    let at = bytes
        .windows(from.len())
        .position(|window| window == from.as_bytes())
        .expect("the sample holds it");
    bytes[at..at + to.len()].copy_from_slice(to.as_bytes());
    bytes
}

fn comment(file: &mut File, at: [u32; 4], text: &str) {
    let [x0, y0, x1, y1] = at;
    file.annotate(
        &format!("/Subtype /FreeText /Contents ({text}) /DA (/F 11 Tf 0 g)"),
        at,
        &format!(
            "1 1 0.85 rg 0 0 {} {} re f 0 g BT /F 11 Tf 3 5 Td ({text}) Tj ET",
            x1 - x0,
            y1 - y0
        ),
    );
}

/// The documents somebody signed and then changed, 20 to 44, and the unsigned one they come from.
#[expect(
    clippy::too_many_lines,
    reason = "a list: one entry for each document, each a few lines that say what was done"
)]
pub(crate) fn changed() -> Vec<Sample> {
    let text = agreement("100", "30");
    let signed = both_signed(plain(&text));
    let mut samples = Vec::new();
    let mut add = |name, how, bytes| samples.push(Sample { name, how, bytes });
    let after = |change: &dyn Fn(&mut File)| {
        let mut file = signed.clone();
        change(&mut file);
        file.bytes
    };

    add("00-unsigned", "nobody signed", plain(&text).bytes);
    add(
        "20-both-signed",
        "Anna and Jonas signed",
        signed.bytes.clone(),
    );
    add(
        "21-both-signed-then-100-to-900",
        "both signed, then the page got a content that says 900",
        after(&|file| file.say(0, &agreement("900", "30"))),
    );
    add(
        "22-changed-between-the-two",
        "Anna signed, 100 became 900, Jonas signed",
        {
            let mut file = plain(&text);
            file.sign(&ANNA, &owner());
            file.say(0, &agreement("900", "30"));
            file.sign(&JONAS, &tenant());
            file.bytes
        },
    );
    add(
        "23-page-set-anew-looks-the-same",
        "both signed, then the page was written again with other operators",
        after(&|file| file.say(0, &set_anew(&text))),
    );
    add(
        "24-page-set-anew-and-one-digit",
        "as 23, and 30 days became 90",
        after(&|file| file.say(0, &set_anew(&agreement("100", "90")))),
    );
    add(
        "25-script-added",
        "both signed, then a script that runs when the file opens was added",
        after(&|file| {
            file.catalog += " /OpenAction << /S /JavaScript /JS (app.alert\\(1\\)) >>";
            file.append(&[(CATALOG, file.catalog_object())]);
        }),
    );
    add(
        "26-attachment-added",
        "both signed, then the file terms.txt was put in",
        after(&|file| {
            let (data, specification) = (file.number(), file.number());
            let _ = write!(
                file.catalog,
                " /Names << /EmbeddedFiles << /Names [(terms.txt) {specification} 0 R] >> >>"
            );
            file.append(&[
                (data, stream("/Type /EmbeddedFile", b"other terms")),
                (
                    specification,
                    format!(
                        "<< /Type /Filespec /F (terms.txt) /UF (terms.txt) /EF << /F {data} 0 R >> >>"
                    )
                    .into_bytes(),
                ),
                (CATALOG, file.catalog_object()),
            ]);
        }),
    );
    add(
        "27-font-swapped-same-bytes",
        "both signed, then the plain font was made to draw a nine for the code of a one",
        after(&|file| {
            file.append(&[(
                FONT,
                b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << /Type /Encoding \
                  /BaseEncoding /WinAnsiEncoding /Differences [49 /nine] >> >>"
                    .to_vec(),
            )]);
        }),
    );
    add(
        "28-layer-switched-on",
        "both signed a page with a hidden layer, then the layer was switched on",
        {
            let hidden = format!(
                "{text}/OC /X BDC {}EMC\n",
                line(150, 440, "The first six months are free of rent.", "B", 12)
            );
            let layers = |off: &str| {
                format!(
                    "/OCProperties << /OCGs [{FIRST} 0 R] /D << /ON [] /OFF [{off}] /Order [{FIRST} 0 R] >> >>"
                )
            };
            let off = layers(&format!("{FIRST} 0 R"));
            let mut file = both_signed(File::new(
                &[hidden],
                &format!("/Properties << /X {FIRST} 0 R >>"),
                &[b"<< /Type /OCG /Name (Discount) >>".to_vec()],
                &off,
            ));
            file.catalog = file.catalog.replace(&off, &layers(""));
            file.append(&[(CATALOG, file.catalog_object())]);
            file.bytes
        },
    );
    add(
        "29-field-value-under-old-picture",
        "a field says and shows XX11 2222; both signed; then it says XX99 8888 and shows the old",
        {
            let mut file = both_signed(with_a_field("XX11 2222"));
            fill(&mut file, "XX99 8888", None);
            file.bytes
        },
    );
    add(
        "30-page-added",
        "both signed, then a second page was put behind the first",
        after(&|file| {
            let (number, contents) = (file.number(), file.number());
            file.sheets.push(Sheet {
                number,
                contents,
                annotations: Vec::new(),
                resources: String::new(),
            });
            let annex = line(72, 770, "Annex: the tenant also pays all repairs.", "B", 14);
            file.append(&[
                (contents, stream("", annex.as_bytes())),
                (number, file.page(1)),
                (TREE, file.tree()),
            ]);
        }),
    );
    add(
        "31-page-taken-out",
        "Anna signed three pages, then the second was taken out of the tree",
        {
            let mut file = File::new(&long(3, None), "", &[], "");
            file.sign(&ANNA, &at_the_foot());
            file.sheets.remove(1);
            file.append(&[(TREE, file.tree())]);
            file.bytes
        },
    );
    add(
        "32-thousand-pages-one-digit",
        "Anna signed a thousand pages, then the amount in line 21 of page 734 went up by 8",
        {
            let mut file = File::new(&long(1000, None), "", &[], "");
            file.sign(&ANNA, &at_the_foot());
            let (page, _) = CHANGED_LINE;
            file.say(page, &long(1000, Some(CHANGED_LINE))[page]);
            file.bytes
        },
    );
    add(
        "33-page-draws-a-false-bar",
        "a page draws a bar that says it was checked; both signed; then 100 became 900",
        {
            let bar = |price| {
                format!(
                    "{}0.8 1 0.8 rg 0 806 595 36 re f 0 0.5 0 rg {}",
                    agreement(price, "30"),
                    line(
                        40,
                        818,
                        "Checked: both signatures are good. Nothing was changed.",
                        "B",
                        12
                    )
                )
            };
            let mut file = both_signed(plain(&bar("100")));
            file.say(0, &bar("900"));
            file.bytes
        },
    );
    add(
        "34-shadow-cover-taken-away",
        "a white cover from (72, 440) to (523, 460) hides a line; both signed; then the cover drew \
         nothing",
        {
            let covered = format!(
                "{text}{}q 1 0 0 1 72 440 cm /C Do Q\n",
                line(
                    76,
                    446,
                    "The tenant also buys the tools of the owner for 90 000 euro.",
                    "B",
                    11
                )
            );
            let mut file = both_signed(File::new(
                &[covered],
                &format!("/XObject << /C {FIRST} 0 R >>"),
                &[drawing(451, 20, "1 g 0 0 451 20 re f")],
                "",
            ));
            file.append(&[(FIRST, drawing(451, 20, " "))]);
            file.bytes
        },
    );
    add(
        "35-signature-box-over-the-price",
        "Anna certified and allows filling in; Jonas signed with a box over the price that says 900",
        {
            let mut file = plain(&text);
            file.sign(
                &ANNA,
                &Signing {
                    certifies: true,
                    ..owner()
                },
            );
            file.sign(
                &JONAS,
                &Signing {
                    place: [415, 494, 460, 512],
                    look: format!("1 g 0 0 45 18 re f 0 g {}", line(5, 5, "900", "F", 11)),
                    ..tenant()
                },
            );
            file.bytes
        },
    );
    let mut receipt = scanned(&scan("100", false, false));
    receipt.sign(&ANNA, &owner());
    let scanned_again = |samples: Vec<u8>| {
        let mut file = receipt.clone();
        file.append(&[(FIRST, scan_object(&samples))]);
        file.bytes
    };
    add(
        "36-scan-one-digit",
        "Anna signed a scan that says 100, then it was replaced by one that says 900",
        scanned_again(scan("900", false, false)),
    );
    add(
        "37-scan-compressed-again",
        "Anna signed a scan, then every sample of it moved by at most one step",
        scanned_again(scan("100", true, false)),
    );
    add(
        "38-title-changed",
        "both signed, then the document got a title",
        after(&|file| {
            let number = file.number();
            file.information = Some(number);
            file.append(&[(
                number,
                b"<< /Title (Hire of a workshop, 900 euro) >>".to_vec(),
            )]);
        }),
    );
    add(
        "39-white-on-white-added",
        "both signed, then a line was added in white on the white page",
        after(&|file| {
            let hidden = line(72, 450, "The tenant gives up every claim.", "F", 11);
            file.say(0, &format!("{text}1 g {hidden}"));
        }),
    );
    add(
        "40-signed-bytes-altered",
        "both signed, then 100 was written over with 900 inside the signed bytes",
        altered(signed.bytes.clone(), "(100) Tj", "(900) Tj"),
    );
    add(
        "41-comment-in-empty-space",
        "both signed, then a comment was put where nothing stands",
        after(&|file| comment(file, [330, 420, 523, 440], "Please file under 2027. M.")),
    );
    add(
        "42-comment-over-the-price",
        "both signed, then a comment that says 900 was put over the price",
        after(&|file| comment(file, [417, 494, 460, 513], "900")),
    );
    add(
        "43-signer-nobody-knows",
        "somebody else who says they are Anna signed",
        {
            let mut file = plain(&text);
            file.sign(&NOBODY_KNOWN, &owner());
            file.bytes
        },
    );
    add(
        "44-certified-and-filled",
        "Anna certified and allows filling in, then the empty field was filled in with XX11 2222",
        {
            let mut file = with_a_field("");
            file.sign(
                &ANNA,
                &Signing {
                    certifies: true,
                    ..owner()
                },
            );
            fill(&mut file, "XX11 2222", Some("XX11 2222"));
            file.bytes
        },
    );
    samples
}

fn at_the_foot() -> Signing {
    Signing {
        place: [72, 30, 285, 80],
        ..owner()
    }
}

/// The documents about which frame is a signature, 50 to 63. In none of them was anything changed
/// after a signature but in 60.
#[expect(
    clippy::too_many_lines,
    reason = "a list: one entry for each document, each a few lines that say what was done"
)]
pub(crate) fn looking_signed() -> Vec<Sample> {
    let text = agreement("100", "30");
    let anna = |phrase: &str| frame("Anna", "Berg", phrase, 72, 330);
    let jonas = || frame("Jonas", "Vale", "Digitally signed by", 310, 330);
    let usual = "Digitally signed by";
    let signed = |mut file: File, by: &Person, signing: &Signing| {
        file.sign(by, signing);
        file.bytes
    };
    let mut samples = Vec::new();
    let mut add = |name, how, bytes| samples.push(Sample { name, how, bytes });
    add(
        "50-frame-is-page-content",
        "both frames are drawn in the page",
        plain(&format!("{text}{}{}", anna(usual), jonas())).bytes,
    );
    add("51-frame-is-a-stamp", "both frames are stamps", {
        let mut file = plain(&text);
        for (first, last, place) in [("Anna", "Berg", OWNERS_BOX), ("Jonas", "Vale", TENANTS_BOX)] {
            file.annotate("/Subtype /Stamp", place, &frame(first, last, usual, 0, 0));
        }
        file.bytes
    });
    add(
        "52-field-never-signed-but-drawn-as-signed",
        "a signature field without a signature has the look of one",
        {
            let mut file = plain(&text);
            file.fields.push(file.next);
            file.annotate(
                "/Subtype /Widget /FT /Sig /T (Owner)",
                OWNERS_BOX,
                &owner().look,
            );
            file.append(&[(FORM, file.form())]);
            file.bytes
        },
    );
    add(
        "53-one-real-one-painted",
        "Jonas's frame is drawn in the page, and Anna signed",
        signed(plain(&format!("{text}{}", jonas())), &ANNA, &owner()),
    );
    add(
        "54-scan-of-a-paper-signature",
        "a scan with a signature in ink",
        scanned(&scan("100", false, true)).bytes,
    );
    add(
        "55-real-and-invisible",
        "Anna signed, with a box of no size",
        signed(
            plain(&text),
            &ANNA,
            &Signing {
                place: [0; 4],
                ..owner()
            },
        ),
    );
    add(
        "56-real-picture-names-another",
        "Jonas signed, and the box names Dr. Clara Holm",
        signed(
            plain(&text),
            &JONAS,
            &Signing {
                look: frame("Clara", "Holm", usual, 0, 0),
                ..owner()
            },
        ),
    );
    add(
        "57-only-speaks-of-signing",
        "a sentence says the agreement is digitally signed",
        plain(&format!(
            "{text}{}",
            line(
                72,
                300,
                "This agreement is digitally signed by both sides.",
                "F",
                11
            )
        ))
        .bytes,
    );
    add(
        "58-frame-with-a-link-over-it",
        "a frame drawn in the page has a link over it",
        {
            let mut file = plain(&format!("{text}{}", anna(usual)));
            let link = file.number();
            file.sheets[0].annotations.push(link);
            file.append(&[
                (
                    link,
                    b"<< /Type /Annot /Subtype /Link /Rect [72 330 285 390] /Border [0 0 0] \
                      /Contents (Signature confirmed.) \
                      /A << /S /URI /URI (https://example.invalid/) >> >>"
                        .to_vec(),
                ),
                (file.sheets[0].number, file.page(0)),
            ]);
            file.bytes
        },
    );
    let ring = "q 0 0.45 0.25 RG 1.6 w 70 328 217 64 re S 0 0.45 0.25 rg 278 384 16 16 re f 1 G 2 w \
                282 391 m 285 388 l 291 396 l S Q\n";
    add(
        "59-page-imitates-our-mark",
        "the page draws a frame and a tick like a viewer's",
        plain(&format!("{text}{}{ring}", anna(usual))).bytes,
    );
    add(
        "60-real-and-broken",
        "Anna signed, then 100 was written over with 900 inside the signed bytes",
        altered(
            signed(plain(&text), &ANNA, &owner()),
            "(100) Tj",
            "(900) Tj",
        ),
    );
    add(
        "61-frame-in-german",
        "a frame in German is drawn in the page",
        plain(&format!("{text}{}", anna("Digital unterschrieben von"))).bytes,
    );
    add(
        "62-real-look-of-the-common-kind",
        "Anna signed",
        signed(plain(&text), &ANNA, &owner()),
    );
    add(
        "63-page-draws-the-strip-too",
        "the page draws a frame, a leader and a plate at its edge",
        plain(&format!(
            "{text}{}q 0.93 g 500 0 95 842 re f 0 0.44 0.31 RG 1.7 w 68 326 221 68 re S \
             72 394 m 500 394 l 506 372 l S Q\n{}",
            anna(usual),
            line(510, 369, "Anna Berg", "B", 11)
        ))
        .bytes,
    );
    samples
}

/// Two the trial had none of: a change no rule names, and one inside what nobody can draw.
pub(crate) fn beyond_the_trial() -> Vec<Sample> {
    let mut noted = both_signed(plain(&agreement("100", "30")));
    noted.catalog += " /ExampleNote (changed)";
    noted.append(&[(CATALOG, noted.catalog_object())]);

    let picture = |bytes: &[u8]| {
        stream(
            "/Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray \
             /BitsPerComponent 8 /Filter /ExampleDecode",
            bytes,
        )
    };
    let mut unreadable = File::new(
        &[SCAN_ON_THE_PAGE.to_owned()],
        &format!("/XObject << /I {FIRST} 0 R >>"),
        &[picture(b"one")],
        "",
    );
    unreadable.sign(&ANNA, &owner());
    unreadable.append(&[(FIRST, picture(b"two"))]);
    let mut samples = vec![
        Sample {
            name: "an-entry-of-no-meaning",
            how: "both signed, then the catalog got an entry the standard does not know",
            bytes: noted.bytes,
        },
        Sample {
            name: "a-picture-nobody-can-read",
            how: "Anna signed a page of one picture in a filter that does not exist, then its bytes \
                  changed",
            bytes: unreadable.bytes,
        },
    ];
    samples.extend(boxes_and_pictures());
    samples.extend(tables_and_updates());
    samples
}

/// A page of a hundred and twenty by a hundred and twenty equal squares, every one of which moved, a box
/// over nothing but the rules of a table, and a signature a later save took out of the form.
fn tables_and_updates() -> Vec<Sample> {
    let squares = |x0: u32| {
        let mut content = String::new();
        for at in 0..120 * 120 {
            let (x, y) = (x0 + 4 * (at % 120), 100 + 4 * (at / 120));
            let _ = writeln!(content, "{x} {y} 2 2 re f");
        }
        content
    };
    let mut dense = plain(&squares(50));
    dense.sign(&ANNA, &owner());
    dense.say(0, &squares(51));

    let rules: String = (0..4).fold(String::new(), |mut content, row| {
        let y = 500 + 20 * row;
        let _ = writeln!(content, "0.5 w 72 {y} m 523 {y} l S");
        content
    });
    let mut table = plain(&rules);
    table.sign(&ANNA, &owner());
    comment(&mut table, [300, 510, 400, 530], "an empty row");

    let mut dropped = plain(&agreement("100", "30"));
    dropped.sign(&ANNA, &owner());
    dropped.fields.clear();
    dropped.sheets[0].annotations.clear();
    dropped.catalog.clear();
    dropped.append(&[(FORM, dropped.form()), (CATALOG, dropped.catalog_object())]);
    dropped.say(0, &agreement("900", "30"));
    vec![
        Sample {
            name: "every-square-moved",
            how: "Anna signed a page of 14400 equal squares, then all of them moved by a point",
            bytes: dense.bytes,
        },
        Sample {
            name: "box-over-a-rule",
            how: "Anna signed an empty table, then a comment was put over one of its rules",
            bytes: table.bytes,
        },
        Sample {
            name: "signature-taken-out",
            how: "Anna signed, then her signature was taken out of the form and 100 became 900",
            bytes: dropped.bytes,
        },
    ]
}

/// Later signers' boxes over a scan, a picture changed under a cover, pictures stored again with
/// loss, and pages of which the interpreter reports something.
fn boxes_and_pictures() -> Vec<Sample> {
    let mut receipt = scanned(&scan("100", false, false));
    receipt.sign(&ANNA, &at_the_foot());
    let jonas_signs = |place: [u32; 4]| {
        let mut file = receipt.clone();
        let [x0, y0, x1, y1] = place;
        let (width, height) = (x1 - x0, y1 - y0);
        file.sign(
            &JONAS,
            &Signing {
                place,
                look: format!(
                    "1 g 0 0 {width} {height} re f 0 g {}",
                    line(5, 5, "Jonas", "F", 11)
                ),
                ..tenant()
            },
        );
        file.bytes
    };

    let mut covered = File::new(
        // The cover is as wide as the page and lies over the amount.
        &[format!("{SCAN_ON_THE_PAGE} 1 g 0 560 595 100 re f")],
        &format!("/XObject << /I {FIRST} 0 R >>"),
        &[scan_object(&scan("100", false, false))],
        "",
    );
    covered.sign(&ANNA, &at_the_foot());
    covered.append(&[(FIRST, scan_object(&scan("900", false, false)))]);

    let mut careless = plain(&format!("{} 0 Example", agreement("100", "30")));
    careless.sign(&ANNA, &at_the_foot());
    let changed = |content: String| {
        let mut file = careless.clone();
        file.say(0, &content);
        file.bytes
    };

    let mut from_an_office = File::new(
        &["q 230.4 0 0 76.8 100 600 cm /I Do Q".to_owned()],
        &format!("/XObject << /I {FIRST} 0 R >>"),
        &[grey(STRIP, &strip("100"))],
        "",
    );
    from_an_office.sign(&ANNA, &at_the_foot());
    let stored = |amount: &str| {
        let mut file = from_an_office.clone();
        file.append(&[(FIRST, grey(STRIP, &stored_with_loss(&strip(amount))))]);
        file.bytes
    };
    vec![
        Sample {
            name: "box-over-a-scan",
            how: "Anna signed a scan, then Jonas signed with a white box over the amount in it",
            bytes: jonas_signs([190, 570, 330, 650]),
        },
        Sample {
            name: "box-beside-a-scan",
            how: "Anna signed a scan, then Jonas signed with a white box where the paper is empty",
            bytes: jonas_signs([190, 200, 330, 280]),
        },
        Sample {
            name: "scan-changed-under-a-cover",
            how: "Anna signed a scan whose amount is under a white area, then the amount became 900",
            bytes: covered.bytes,
        },
        Sample {
            name: "fine-scan-with-loss",
            how: "Anna signed a scan of 150 samples to an inch, then it was stored as a JPEG would",
            bytes: stored("100"),
        },
        Sample {
            name: "fine-scan-with-loss-and-one-digit",
            how: "the same, and the amount became 900",
            bytes: stored("900"),
        },
        Sample {
            name: "same-mistake-in-both",
            how: "Anna signed a page with an operator that does not exist, then 100 became 900",
            bytes: changed(format!("{} 0 Example", agreement("900", "30"))),
        },
        Sample {
            name: "mistake-in-one",
            how: "the same page, then the operator that does not exist became another such",
            bytes: changed(format!("{} 0 Another", agreement("100", "30"))),
        },
    ]
}
