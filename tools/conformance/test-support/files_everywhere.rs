//! A document of three pages that carries a file in each of five places (ISO 32000-2 §7.11.4, §14.13):
//! its catalog, its second page, a note on its third, a form that page draws, and its structure tree.

/// The names of the files, the catalog's first, then page by page, then the structure's.
pub(crate) const EVERY_NAME: [&str; 5] = [
    "catalog.txt",
    "page.txt",
    "note.txt",
    "form.txt",
    "structure.txt",
];

/// What [`EVERY_NAME`]'s file `name` holds.
pub(crate) fn held(name: &str) -> String {
    format!("what {name} holds")
}

/// The document.
pub(crate) fn bytes() -> Vec<u8> {
    use std::fmt::Write as _;
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 8 0 R \
         /Names << /EmbeddedFiles << /Names [(catalog.txt) 10 0 R] >> >> \
         /MarkInfo << /Marked true >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 /MediaBox [0 0 200 200] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /Resources << >> >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /Resources << >> /AF [12 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /Resources << /XObject << /X 7 0 R >> >> /Annots [6 0 R] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /FileAttachment /Rect [20 20 40 40] /F 4 /FS 14 0 R >>"
            .to_owned(),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /AF [16 0 R] /Length 0 >>\n\
         stream\n\nendstream"
            .to_owned(),
        "<< /Type /StructTreeRoot /K 9 0 R >>".to_owned(),
        "<< /Type /StructElem /S /Document /P 8 0 R /AF [18 0 R] >>".to_owned(),
    ];
    for (stream, name) in (11_usize..).step_by(2).zip(EVERY_NAME) {
        let payload = held(name);
        objects.push(format!(
            "<< /Type /Filespec /F ({name}) /UF ({name}) /AFRelationship /Data \
             /EF << /F {stream} 0 R >> >>"
        ));
        objects.push(format!(
            "<< /Type /EmbeddedFile /Subtype /text#2Fplain /Params << /Size {length} \
             /ModDate (D:20270101000000Z) >> /Length {length} >>\nstream\n{payload}\nendstream",
            length = payload.len()
        ));
    }
    let mut out = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (number, object) in (1_usize..).zip(&objects) {
        offsets.push(out.len());
        let _ = write!(out, "{number} 0 obj\n{object}\nendobj\n");
    }
    let (xref, size) = (out.len(), objects.len().saturating_add(1));
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}
