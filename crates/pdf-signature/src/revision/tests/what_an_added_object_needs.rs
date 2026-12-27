//! What an admitted object names and cannot hold itself: a lock and a seed value, which ISO 32000-2
//! Table 235 has be indirect references, the stream of an attached file or a sound, a button's icon,
//! an action. Each is permitted from the level that permits the object naming it (ADR 10434), beside
//! the same object used for something else as well, or holding something else.

use super::what_a_change_was::{LEVELS, SECOND_VALUE, after, signed_with_page};
use super::*;
use crate::revision::Kind;

/// The fixture's page, listing `annotations`.
fn page(annotations: &str) -> String {
    format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{annotations}] >>")
}

/// A catalog whose form holds `fields` beside the certification's.
fn catalog(fields: &str) -> String {
    format!(
        "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
         /AcroForm << /Fields [5 0 R {fields}] /SigFlags 3 >> >>"
    )
}

/// A stream with the dictionary entries `entries`.
fn stream(entries: &str) -> String {
    format!("<< {entries} /Length 4 >>\nstream\ndata\nendstream")
}

/// Asserts that `comparison` is permitted from the level `from`, counted from 0, and from no lower
/// one; at none where it is `None`.
fn is_permitted_from(case: &str, comparison: &Comparison, from: Option<usize>) {
    let first = LEVELS.iter().position(|&level| {
        matches!(
            comparison.against(level),
            Judgement::WithinWhatIsPermitted { .. }
        )
    });
    assert_eq!(
        first,
        from,
        "{case}: {:?}",
        detail(comparison, Modification::FormFillingAndAnnotation)
    );
}

/// A second signature applied in a new field that states `more`, with the objects `with`.
fn signed_again(more: &str, with: &[(u32, &str)]) -> Comparison {
    let field = format!(
        "<< /FT /Sig /T (Approval) /V 8 0 R /Type /Annot /Subtype /Widget /F 132 /P 3 0 R \
         /Rect [0 0 5 5] /AP << /N 7 0 R >> {more} >>"
    );
    let page = page("6 0 R");
    let catalog = catalog("6 0 R");
    let mut objects = vec![
        (1, catalog.as_str()),
        (3, page.as_str()),
        (6, field.as_str()),
        (8, SECOND_VALUE),
    ];
    if with.iter().all(|(number, _)| *number != 7) {
        objects.push((7, APPEARANCE));
    }
    objects.extend_from_slice(with);
    after(signed_file(&[]), &objects)
}

/// **A lock and a seed value are objects of their own.** Table 235 of both: "(Optional; shall be an
/// indirect reference; PDF 1.5)". What they may hold is Table 236's and Table 237's entries.
#[test]
fn an_added_signature_field_names_its_lock_and_its_seed_value() {
    for (more, object) in [
        ("/Lock 9 0 R", "<< /Type /SigFieldLock /Action /All >>"),
        (
            "/Lock 9 0 R",
            "<< /Type /SigFieldLock /Action /Include /Fields [(Total) (Name)] /P 1 >>",
        ),
        ("/Lock 9 0 R", "<< /Action /Exclude /Fields 10 0 R >>"),
        ("/SV 9 0 R", "<< /Type /SV /Ff 0 >>"),
        (
            "/SV 9 0 R",
            "<< /Filter /Adobe.PPKLite /SubFilter [/ETSI.CAdES.detached] /Cert 11 0 R \
             /MDP << /P 0 >> /TimeStamp << /URL (https://example.org) /Ff 0 >> \
             /AbcdPrivate (a handler's) >>",
        ),
    ] {
        let named = [
            (9, object),
            (10, "[(Total)]"),
            (
                11,
                "<< /Type /SVCert /Ff 1 /Subject [<30>] /KeyUsage [(1)] >>",
            ),
        ];
        // An object nothing names is outside the document (§7.7.1).
        let comparison = signed_again(more, &named);
        is_permitted_from(object, &comparison, Some(1));
        // The seal draws with it as well.
        let seal = APPEARANCE.replace("/BBox", "/Resources << /Properties << /L 9 0 R >> >> /BBox");
        let mut drawn = named.to_vec();
        drawn.push((7, &seal));
        is_permitted_from("drawn with", &signed_again(more, &drawn), None);
    }
    let lock = "<< /Type /SigFieldLock /Action /All >>";
    for (case, more, object) in [
        (
            "a script beside a lock",
            "/Lock 9 0 R",
            "<< /Action /All /JS (x) >>",
        ),
        (
            "another object",
            "/Lock 9 0 R",
            "<< /Type /Annot /Action /All >>",
        ),
        (
            "a stream",
            "/Lock 9 0 R",
            "<< /Action /All /Length 0 >>\nstream\n\nendstream",
        ),
        (
            "a lock with no action",
            "/Lock 9 0 R",
            "<< /Type /SigFieldLock >>",
        ),
        ("a lock for a seed value", "/SV 9 0 R", lock),
        (
            "a page",
            "/SV 9 0 R",
            "<< /Type /Page /MediaBox [0 0 9 9] >>",
        ),
        (
            "a stream in a seed value",
            "/SV 9 0 R",
            "<< /Type /SV /Cert 7 0 R >>",
        ),
        (
            "one object as both",
            "/SV 9 0 R /Lock 9 0 R",
            "<< /Action /All >>",
        ),
        // Written in the field it says the same (§7.3.10).
        (
            "a script written in the field",
            "/Lock << /Action /All /JS (x) >>",
            "null",
        ),
    ] {
        is_permitted_from(case, &signed_again(more, &[(9, object)]), None);
    }
}

/// The signed document with the field `field`, object 7, written again as `now`.
fn written_again(field: &str, now: &str, with: &[(u32, &str)]) -> Comparison {
    let widget = |field: &str| {
        format!("<< {field} /Type /Annot /Subtype /Widget /Rect [0 0 5 5] /P 3 0 R >>")
    };
    let signed = signed_with_page(&catalog("7 0 R"), &page("7 0 R"), &["null", &widget(field)]);
    let now = widget(now);
    let mut objects = vec![(7, now.as_str())];
    objects.extend_from_slice(with);
    after(signed, &objects)
}

/// **Several items of a list are its value and its `/I`**, which Table 234 asks for "when the value
/// of the choice field is an array". It names the items the value names, or it was not written with
/// that value.
#[test]
fn several_items_chosen_in_a_list_are_a_field_filled_in() {
    let list = "/FT /Ch /Ff 2097152 /T (Answer) /Opt [(a) (b) (c)]";
    let named = "/FT /Ch /Ff 2097152 /T (Answer) /Opt [[(1) (Red)] [(1) (Blue)] [(2) (Red)]]";
    for (field, value, from) in [
        (list, "/V [(a) (c)] /I [0 2]", Some(1)),
        (list, "/V [(a) (c)] /I [0 2] /TI 1", Some(1)),
        (list, "/V (b) /I [1]", Some(1)),
        // By the export value or by the name shown, of which two may be alike.
        (named, "/V [(1) (2)] /I [1 2]", Some(1)),
        (named, "/V (Blue) /I [1]", Some(1)),
        (named, "/V (Red) /I [2]", Some(1)),
        // The value came by itself, and another reader takes it from there.
        (list, "/V [(a) (c)]", Some(1)),
        (list, "/V [(a) (c)] /I [0 1]", None),
        (list, "/V [(a) (c)] /I [0]", None),
        (list, "/V (a) /I [0 1]", None),
        (list, "/V (a) /I [0 0]", None),
        (list, "/V (a) /I [7]", None),
        (list, "/V (a) /I [0 (b)]", None),
        (list, "/V (a) /I (a)", None),
        // None is selected, and one is named.
        (list, "/V (a) /I []", None),
        (list, "/V (other) /I []", None),
        (list, "/I [0]", None),
        (list, "/TI 2", None),
        (list, "/V (a) /TI (b)", None),
        // It is a choice's, and no text field's.
        ("/FT /Tx /T (Answer) /Opt [(a)]", "/V (a) /I [0]", None),
    ] {
        let comparison = written_again(field, &format!("{field} {value}"), &[]);
        is_permitted_from(&format!("{field} {value}"), &comparison, from);
    }
    // Chosen before, and none now.
    let chosen = format!("{list} /V [(a) (c)] /I [0 2]");
    for (now, from) in [
        (list.to_owned(), Some(1)),
        (format!("{list} /V (b) /I [1]"), Some(1)),
        // The update left `/I` as it stood: "the V entry shall be used" where they differ.
        (format!("{list} /V (b) /I [0 2]"), Some(1)),
    ] {
        is_permitted_from(&now, &written_again(&chosen, &now, &[]), from);
    }
}

/// **`/I` alone tells two items of one export value apart**, which is what Table 234 requires it for:
/// "when two or more elements in the Opt array have different names but the same export value". And no
/// item is selected where a person typed a text that is none of them (Table 233, bit 19).
#[test]
fn an_item_is_chosen_by_its_place_and_a_typed_text_by_none() {
    let named = "/FT /Ch /T (Answer) /Opt [[(1) (Red)] [(1) (Blue)] [(2) (Green)]]";
    let first = format!("{named} /V (1) /I [0]");
    for (value, from) in [
        ("/V (1) /I [1]", Some(1)),
        ("/V (1) /I [2]", None),
        ("/V (1) /I [0 1]", None),
        ("/V (1) /I []", None),
        ("/V (1)", None),
    ] {
        let now = format!("{named} {value}");
        let comparison = written_again(&first, &now, &[]);
        is_permitted_from(value, &comparison, from);
        if from.is_some() {
            let kinds = comparison.kinds();
            assert!(kinds.iter().any(|(kind, _)| *kind == Kind::FieldFilledIn));
        }
    }
    // One that named another item than the value when it was signed is no choice made since.
    let differs = format!("{named} /V (1) /I [2]");
    let now = format!("{named} /V (1) /I [1]");
    is_permitted_from("differs", &written_again(&differs, &now, &[]), None);

    let combo = |flags: u32| format!("/FT /Ch /Ff {flags} /T (Answer) /Opt [(a) [(b) (Bee)]]");
    for (flags, value, from) in [
        (393_216, "/V (other) /I []", Some(1)),
        (393_216, "/V (a) /I [0]", Some(1)),
        (393_216, "/V (a) /I []", None),
        (393_216, "/V (Bee) /I []", None),
        (393_216, "/V (other) /I [0]", None),
        (131_072, "/V (other) /I []", None),
    ] {
        let was = combo(flags);
        let now = format!("{was} {value}");
        is_permitted_from(&now, &written_again(&was, &now, &[]), from);
    }
}

/// **A name may be shown for one item and be another's export value**, and the values are of one kind.
#[test]
fn values_are_read_as_export_values_or_as_names_shown() {
    let list = "/FT /Ch /Ff 2097152 /T (Answer) /Opt [[(b) (a)] [(c) (b)]]";
    for value in ["/V [(a) (b)] /I [0 1]", "/V [(b) (c)] /I [0 1]"] {
        let now = format!("{list} {value}");
        is_permitted_from(value, &written_again(list, &now, &[]), Some(1));
    }
}

/// **A rich text field's value is written twice.** Table 231, bit 26: "If the field has a value, the
/// RV entry of the field dictionary" ... "shall specify the rich text string". What it says is the
/// value's text.
#[test]
fn a_rich_text_field_filled_in_is_a_field_filled_in() {
    let rich = "/FT /Tx /Ff 33554432 /T (Remarks)";
    let body = "<?xml version=\"1.0\"?><body xmlns=\"http://www.w3.org/1999/xhtml\"><p>Fish \
                &amp; <b>chips</b></p><p>today</p></body>";
    let own = stream("")
        .replace("data", "<p>x</p>")
        .replace("/Length 4", "/Length 8");
    for (field, value, from) in [
        (rich, "/V (x) /RV (<body>x</body>)".to_owned(), Some(1)),
        (
            rich,
            format!("/V (Fish & chips\\rtoday) /RV ({body})"),
            Some(1),
        ),
        (rich, "/V (x) /RV 9 0 R".to_owned(), Some(1)),
        (rich, "/V (x)".to_owned(), Some(1)),
        (rich, "/V (x) /RV (<body>y</body>)".to_owned(), None),
        (rich, "/V (x) /RV (<body>x)".to_owned(), None),
        (rich, "/V (x) /RV [1]".to_owned(), None),
        (rich, "/RV (<body>x</body>)".to_owned(), None),
        // No text of a field that is not a rich text field, and an entry of its widget's.
        (
            "/FT /Tx /T (Remarks)",
            "/V (x) /RV (<body>x</body>)".to_owned(),
            Some(2),
        ),
    ] {
        let now = format!("{field} {value}");
        is_permitted_from(&now, &written_again(field, &now, &[(9, &own)]), from);
    }
    // The words as they were in another style are how the widget looks.
    let was = format!("{rich} /V (x) /RV (<body>x</body>)");
    for (now, from) in [("<body><b>x</b></body>", Some(2)), ("<body>y</body>", None)] {
        let restyled = format!("{rich} /V (x) /RV ({now})");
        is_permitted_from(now, &written_again(&was, &restyled, &[]), from);
    }
}

/// **A value may be an object of its own** (§7.3.10), and a long text is a stream, which has to be
/// (§7.3.8).
#[test]
fn a_field_filled_in_may_name_its_value() {
    let text = "/FT /Tx /T (Remarks)";
    let long = stream("");
    for (value, from) in [
        ("(Ada)", Some(1)),
        ("/Yes", Some(1)),
        ("[(a) (b)]", Some(1)),
        (long.as_str(), Some(1)),
        ("<< /S /URI /URI (https://example.org) >>", None),
        ("[3 0 R]", None),
    ] {
        let now = format!("{text} /V 9 0 R");
        is_permitted_from(value, &written_again(text, &now, &[(9, value)]), from);
        // Beside it the field runs what it is filled in with.
        let runs = format!("{now} /A 9 0 R");
        is_permitted_from(value, &written_again(text, &runs, &[(9, value)]), None);
    }
}

/// **A button's icon is named twice**: by Table 192's `/I`, which "shall be an indirect reference",
/// and by the appearance that draws it. One the appearance does not draw is the button's all the
/// same.
#[test]
fn a_buttons_new_icon_is_an_annotation_modified() {
    let button = "/FT /Btn /Ff 65536 /T (Go)";
    let form = |more: &str| {
        stream(&format!(
            "/Type /XObject /Subtype /Form /BBox [0 0 9 9] {more}"
        ))
    };
    let (draws, blank, icon) = (
        form("/Resources << /XObject << /I 9 0 R >> >>"),
        form(""),
        form(""),
    );
    for (case, shown) in [("drawn", &draws), ("named alone", &blank)] {
        let now = format!("{button} /MK << /I 9 0 R /IF << /SW /A >> >> /AP << /N 8 0 R >>");
        let comparison = written_again(button, &now, &[(8, shown), (9, &icon)]);
        is_permitted_from(case, &comparison, Some(2));
    }
    // What `/MK` names is an icon at those three entries and nowhere else.
    let now = format!("{button} /MK << /BG 9 0 R >>");
    is_permitted_from(
        "a colour",
        &written_again(button, &now, &[(9, &icon)]),
        None,
    );
}

/// Page 3 with the annotation `annotation` more, object 6, and the objects `with`.
fn annotated(annotation: &str, with: &[(u32, &str)]) -> Comparison {
    let page = page("6 0 R");
    let mut objects = vec![(3, page.as_str()), (6, annotation)];
    objects.extend_from_slice(with);
    after(signed_file(&[]), &objects)
}

/// **An attached file is an object, and so is a sound.** Table 187's `/FS` is "(Required) The file
/// associated with this annotation", its data an embedded file stream; Table 188's `/Sound` is a
/// stream. An annotation that names them is created by level 3 and by no level below.
#[test]
fn an_added_annotation_names_its_file_and_its_sound() {
    let attached = |file: &str| {
        format!("<< /Type /Annot /Subtype /FileAttachment /Rect [0 0 5 5] /FS {file} >>")
    };
    let specification = "<< /Type /Filespec /F (a.txt) /UF (a.txt) /EF << /F 9 0 R /UF 9 0 R >> \
                         /Desc (The order) /AFRelationship /Data >>";
    let file = stream("/Type /EmbeddedFile /Subtype /text#2Fplain /Params << /Size 10 0 R >>");
    for (case, named) in [("named", "8 0 R"), ("written there", specification)] {
        let objects = [(8, specification), (9, file.as_str()), (10, "4")];
        is_permitted_from(case, &annotated(&attached(named), &objects), Some(2));
    }
    let sound = "<< /Type /Annot /Subtype /Sound /Rect [0 0 5 5] /Sound 8 0 R >>";
    let sampled = stream("/Type /Sound /R 8000 /C 1 /B 8");
    is_permitted_from("a sound", &annotated(sound, &[(8, &sampled)]), Some(2));
    let associated = "<< /Type /Annot /Subtype /Text /Rect [0 0 5 5] /AF [8 0 R] >>";
    let objects = [(8, specification), (9, file.as_str()), (10, "4")];
    is_permitted_from("associated", &annotated(associated, &objects), Some(2));

    for (case, annotation, eighth, ninth) in [
        (
            "a file specification that acts",
            attached("8 0 R"),
            specification.replace("/Desc (The order)", "/JS (x)"),
            file.clone(),
        ),
        (
            "a file that is a form",
            attached("8 0 R"),
            specification.to_owned(),
            stream("/Type /XObject /Subtype /Form /BBox [0 0 9 9]"),
        ),
        (
            "a file at another entry",
            attached("(a.txt)").replace("/FS", "/OC 8 0 R /FS"),
            specification.to_owned(),
            file.clone(),
        ),
        (
            "a file for a sound",
            sound.to_owned(),
            file.clone(),
            file.clone(),
        ),
    ] {
        let objects = [(8, eighth.as_str()), (9, ninth.as_str()), (10, "4")];
        is_permitted_from(case, &annotated(&annotation, &objects), None);
    }
}

/// **A file the annotation draws as well is no file alone**: each name an added object has is asked.
#[test]
fn a_file_that_is_drawn_is_a_change() {
    let annotation = "<< /Type /Annot /Subtype /FileAttachment /Rect [0 0 5 5] /FS 8 0 R \
                      /AP << /N 7 0 R >> >>";
    let specification = "<< /Type /Filespec /F (a.txt) /EF << /F 9 0 R >> >>";
    let file = stream("");
    for (more, from) in [
        ("", Some(2)),
        ("/Resources << /XObject << /X 9 0 R >> >>", None),
    ] {
        let icon = APPEARANCE.replace("/BBox", &format!("{more} /BBox"));
        let objects = [(7, icon.as_str()), (8, specification), (9, &file)];
        is_permitted_from(more, &annotated(annotation, &objects), from);
    }
}

/// **An action is the annotation's whether or not it is an object of its own** (§7.3.10). Table 176
/// gives a link its `/A`, and creating an annotation is level 3's; level 2 has no annotation to give
/// one to, and a signature field that acts is not signing (ADR 10379).
#[test]
fn an_added_annotation_names_its_action() {
    let link = |more: &str| {
        format!("<< /Type /Annot /Subtype /Link /Rect [0 0 5 5] /Border [0 0 0] {more} >>")
    };
    let uri = "<< /Type /Action /S /URI /URI (https://example.org) >>";
    let script = stream("");
    for (case, more, action, from) in [
        ("a link", "/A 8 0 R", uri, Some(2)),
        (
            "a chain",
            "/A 8 0 R",
            "<< /S /GoTo /D [3 0 R /Fit] /Next [9 0 R] >>",
            Some(2),
        ),
        (
            "a script",
            "/A 8 0 R",
            "<< /S /JavaScript /JS 10 0 R >>",
            Some(2),
        ),
        (
            "a script written there",
            "/A << /S /JavaScript /JS 10 0 R >>",
            uri,
            Some(2),
        ),
        ("a trigger", "/AA << /E 8 0 R >>", uri, Some(2)),
        ("triggers", "/AA 8 0 R", "<< /E 9 0 R /X 9 0 R >>", Some(2)),
        (
            "no action",
            "/A 8 0 R",
            "<< /URI (https://example.org) >>",
            None,
        ),
        (
            "an annotation for an action",
            "/A 8 0 R",
            "<< /Type /Annot /Subtype /Text /S /URI /Rect [0 0 9 9] >>",
            None,
        ),
        (
            "an action for triggers",
            "/AA 8 0 R",
            "<< /S 9 0 R >>",
            None,
        ),
        ("an action as a layer", "/OC 8 0 R", uri, None),
    ] {
        let objects = [(8, action), (9, uri), (10, script.as_str())];
        is_permitted_from(case, &annotated(&link(more), &objects), from);
    }
    // A signature field states none, by its number as in its own words.
    for more in ["/A 9 0 R", "/AA << /E 9 0 R >>"] {
        is_permitted_from(more, &signed_again(more, &[(9, uri)]), None);
    }
    assert!(annotated(&link("/A 8 0 R"), &[(8, uri)]).brings_an_action());
    assert!(annotated(&link("/AA << /PO << /S /Named /N /NextPage >> >>"), &[]).brings_an_action());
    assert!(!annotated(&link("/Dest [3 0 R /Fit]"), &[]).brings_an_action());
}

/// **A button that shows another state than its field holds.** §12.7.5.2.3: "The value of the V key
/// shall also be the value of the AS key." The level permits the writing, and the difference is said;
/// a button that was so when it was signed is not the update's.
#[test]
fn a_button_shown_in_another_state_than_its_value_is_said() {
    let states = "/AP << /N << /Yes 8 0 R /Off 9 0 R >> >>";
    let ticked = format!("/FT /Btn /T (Agreed) {states}");
    let radio = format!("/FT /Btn /Ff 32768 /T (Agreed) {states}");
    for (case, field, was, now, said) in [
        (
            "ticked",
            &ticked,
            "/V /Off /AS /Off",
            "/V /Yes /AS /Yes",
            false,
        ),
        (
            "shown alone",
            &ticked,
            "/V /Off /AS /Off",
            "/V /Off /AS /Yes",
            true,
        ),
        (
            "held alone",
            &ticked,
            "/V /Off /AS /Off",
            "/V /Yes /AS /Off",
            true,
        ),
        ("of no value", &ticked, "/AS /Off", "/AS /Yes", true),
        (
            "so before",
            &ticked,
            "/V /Off /AS /Yes",
            "/V /Off /AS /Yes /M (D:2026)",
            false,
        ),
        (
            "a radio button",
            &radio,
            "/V /Off /AS /Off",
            "/V /Off /AS /Yes",
            true,
        ),
        // The page shows that nothing was chosen.
        (
            "a radio button of a value",
            &radio,
            "/V /Off /AS /Off",
            "/V /Yes /AS /Off",
            true,
        ),
    ] {
        let comparison = written_again(&format!("{field} {was}"), &format!("{field} {now}"), &[]);
        is_permitted_from(case, &comparison, Some(1));
        assert_eq!(comparison.shows_another_state(), said, "{case}");
    }
    // At level 3 the same box may move in the same update.
    let comparison = written_again(
        &format!("{ticked} /V /Off /AS /Off"),
        &format!("{ticked} /V /Off /AS /Yes /BS << /W 2 >>"),
        &[],
    );
    is_permitted_from("a box with another border", &comparison, Some(2));
    assert!(
        comparison.shows_another_state(),
        "a box with another border"
    );
}

/// **A set of radio buttons is asked as one** (§12.7.5.2.4: "The parent field's V entry holds a name
/// object corresponding to the appearance state of whichever child field is currently in the on
/// state"). One that is off beside the one that is on says nothing.
#[test]
fn a_set_of_radio_buttons_with_a_value_and_none_on_is_said() {
    let field =
        |value: &str| format!("<< /FT /Btn /Ff 32768 /T (Answer) {value} /Kids [7 0 R 8 0 R] >>");
    let kid = |own: &str, state: &str| {
        format!(
            "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /Rect [0 0 5 5] /P 3 0 R \
             /AS /{state} /AP << /N << /{own} 9 0 R /Off 9 0 R >> >> >>"
        )
    };
    for (case, own, was, now, said) in [
        ("none on", ["A", "B"], ["Off", "Off"], ["Off", "Off"], true),
        ("on", ["A", "B"], ["Off", "Off"], ["Off", "B"], false),
        ("another", ["A", "B"], ["Off", "Off"], ["A", "Off"], true),
        ("alike", ["B", "B"], ["Off", "Off"], ["B", "Off"], false),
        (
            "alike, none",
            ["B", "B"],
            ["Off", "Off"],
            ["Off", "Off"],
            true,
        ),
    ] {
        let signed = signed_with_page(
            &catalog("6 0 R"),
            &page("7 0 R 8 0 R"),
            &[
                &field(""),
                &kid(own[0], was[0]),
                &kid(own[1], was[1]),
                APPEARANCE,
            ],
        );
        let (value, one, other) = (field("/V /B"), kid(own[0], now[0]), kid(own[1], now[1]));
        let mut objects = vec![(6, value.as_str())];
        if now[0] != was[0] {
            objects.push((7, &one));
        }
        if now[1] != was[1] {
            objects.push((8, &other));
        }
        let comparison = after(signed, &objects);
        is_permitted_from(case, &comparison, Some(1));
        assert_eq!(comparison.shows_another_state(), said, "{case}");
    }
    // A check box with a name of its own that takes its value from the field above (Table 226).
    let named = kid("B", "Off").replace("/Type /Annot", "/Type /Annot /T (One)");
    let own = named.replace("/T (One)", "/T (Two) /V /Off");
    let above = |value: &str| format!("<< /FT /Btn /T (Answer) {value} /Kids [7 0 R 8 0 R] >>");
    for (kids, said) in [([&named, &own], true), ([&own, &own], false)] {
        let signed = signed_with_page(
            &catalog("6 0 R"),
            &page("7 0 R 8 0 R"),
            &[&above("/V /Off"), kids[0], kids[1], APPEARANCE],
        );
        let comparison = after(signed, &[(6, &above("/V /B"))]);
        is_permitted_from("a value from above", &comparison, Some(1));
        assert_eq!(comparison.shows_another_state(), said, "from above");
    }
    // The value stood, and the update turned the button of it off.
    let signed = signed_with_page(
        &catalog("6 0 R"),
        &page("7 0 R 8 0 R"),
        &[
            &field("/V /B"),
            &kid("A", "Off"),
            &kid("B", "B"),
            APPEARANCE,
        ],
    );
    let comparison = after(signed, &[(8, &kid("B", "Off"))]);
    assert!(comparison.shows_another_state(), "turned off");
}

/// **A value that no button has a state for is said** (review 3390 C04): the form holds an answer and the
/// page shows none. Where one is on, or the file leaves the state to the value (ADR 9798), or nothing
/// was answered, there is nothing to say.
#[test]
fn a_value_no_button_has_a_state_for_is_said() {
    let states = "/AP << /N << /Yes 8 0 R /Off 9 0 R >> >>";
    for (value, said) in [
        ("/V /Zzz", true),
        ("/V (Zzz)", true),
        ("/V /", false),
        ("/V ()", false),
        ("/V /Off /M (D:2026)", false),
    ] {
        let field = format!("/FT /Btn /T (Agreed) {states} /AS /Off");
        let comparison = written_again(
            &format!("{field} /V /Off"),
            &format!("{field} {value}"),
            &[],
        );
        if !value.contains("/M") {
            is_permitted_from(value, &comparison, Some(1));
        }
        assert_eq!(comparison.shows_another_state(), said, "{value}");
    }
    let kid = |own: &str, more: &str| {
        format!(
            "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /Rect [0 0 5 5] /P 3 0 R {more} \
             /AP << /N << /{own} 9 0 R /Off 9 0 R >> >> >>"
        )
    };
    let named = "/T (One) /AS /Off";
    for (case, flags, now, kids, on, said) in [
        (
            "radio, of no button",
            32768,
            "C",
            ["/AS /Off"; 2],
            None,
            true,
        ),
        ("boxes, of no button", 0, "C", ["/AS /Off"; 2], None, true),
        (
            "boxes, one on",
            0,
            "B",
            ["/AS /Off"; 2],
            Some("/AS /B"),
            false,
        ),
        (
            "radio, by its value",
            32768,
            "B",
            ["/AS /Off", ""],
            None,
            false,
        ),
        // A box of its own name below the value says whether it is chosen, and another one is.
        (
            "a box of its own name",
            0,
            "B",
            [named, "/AS /Off"],
            Some("/AS /B"),
            false,
        ),
    ] {
        let field = |value: &str| {
            format!("<< /FT /Btn /Ff {flags} /T (Answer) {value} /Kids [7 0 R 8 0 R] >>")
        };
        let signed = signed_with_page(
            &catalog("6 0 R"),
            &page("7 0 R 8 0 R"),
            &[
                &field(""),
                &kid("A", kids[0]),
                &kid("B", kids[1]),
                APPEARANCE,
            ],
        );
        let value = field(&format!("/V /{now}"));
        let on = on.map(|state| kid("B", state));
        let mut objects = vec![(6, value.as_str())];
        objects.extend(on.as_deref().map(|on| (8, on)));
        let comparison = after(signed, &objects);
        is_permitted_from(case, &comparison, Some(1));
        assert_eq!(comparison.shows_another_state(), said, "{case}");
    }
}
