//! A `draw`'s `ui` other than a text widget or a barcode (XFA 3.3 page 877): it only controls how
//! the draw's fixed content is presented, as a field's does when the field takes no input. Each
//! draw here lies at the content area's origin unless it states an offset.

use super::{laid, named, near};

/// Pages 491 and 753: an image edit widget that is not selected presents the image that is its
/// value, inside the widget's own border and margin (page 54), as an `imageEdit` field does. A
/// draw whose value is no image is declined by name and presented without the widget.
#[test]
fn a_draw_s_image_edit_widget_frames_its_image() {
    let (template, layout) = laid(
        "<draw name=\"I\" w=\"2in\" h=\"1in\"><ui><imageEdit><border><edge thickness=\"1pt\"/>\
         </border><margin topInset=\"3pt\" leftInset=\"4pt\"/></imageEdit></ui><value><image \
         contentType=\"image/png\">iVBORw0KGgo=</image></value></draw>\
         <draw name=\"T\" y=\"2in\"><ui><imageEdit/></ui><value><text>abc</text></value></draw>",
    );
    let framed = named(&template, &layout, "I");
    let widget = framed.widget.as_ref().expect("a widget frame");
    assert!(widget.border.is_some());
    assert!(near(widget.region.w, 144.0) && near(widget.region.h, 72.0));
    let image = framed.image.as_ref().expect("its image");
    // The image lies inside the widget's margin: 4 points from the left, 3 from the top.
    assert!(near(image.region.x, 4.0) && near(image.region.y, 3.0));
    assert!(near(image.region.w, 140.0) && near(image.region.h, 69.0));
    assert!(layout.declined.iter().all(|remark| remark.object != "I"));
    let text = named(&template, &layout, "T");
    assert!(text.widget.is_none());
    assert_eq!(text.text[0].text, "abc");
    assert!(
        layout
            .declined
            .iter()
            .any(|remark| remark.object == "T" && remark.what.contains("page 491"))
    );
}

/// Pages 490–491 and 673: a `defaultUi` presents its value through the widget its type names —
/// text through a `textEdit`, a number through a `numericEdit`, an image through an `imageEdit` —
/// and holds no border or margin of its own, so the widget frames nothing and the value lies at
/// the draw's content region. A geometric figure, which the table pairs with no widget, is drawn
/// as itself and declined by name, and so is a `boolean`, whose check box no items give an on
/// value.
#[test]
fn a_draw_s_default_ui_presents_its_value_through_the_widget_its_type_names() {
    let (template, layout) = laid(
        "<draw name=\"T\"><ui><defaultUi/></ui><value><text>abc</text></value></draw>\
         <draw name=\"N\" y=\"1in\"><ui><defaultUi/></ui><value><integer>12</integer></value>\
         </draw><draw name=\"I\" y=\"2in\" w=\"1in\" h=\"1in\"><ui><defaultUi/></ui><value><image \
         contentType=\"image/png\">iVBORw0KGgo=</image></value></draw>\
         <draw name=\"L\" y=\"3in\" w=\"1in\" h=\"1pt\"><ui><defaultUi/></ui><value><line/>\
         </value></draw><draw name=\"B\" y=\"4in\"><ui><defaultUi/></ui><value><boolean>1\
         </boolean></value></draw>",
    );
    for name in ["T", "N", "I"] {
        let node = named(&template, &layout, name);
        let widget = node.widget.as_ref().expect("a widget");
        assert!(widget.border.is_none(), "{name}");
        assert!(layout.declined.iter().all(|remark| remark.object != name));
    }
    assert_eq!(named(&template, &layout, "T").text[0].text, "abc");
    assert!(near(named(&template, &layout, "T").text[0].x, 0.0));
    assert_eq!(named(&template, &layout, "N").text[0].text, "12");
    let image = named(&template, &layout, "I")
        .image
        .as_ref()
        .expect("its image");
    assert!(near(image.region.w, 72.0) && near(image.region.h, 72.0));
    let line = named(&template, &layout, "L");
    assert!(line.widget.is_none() && line.figure.is_some());
    let boolean = named(&template, &layout, "B");
    assert!(boolean.widget.is_none());
    assert_eq!(boolean.text[0].text, "1");
    for (name, page) in [("L", "877"), ("B", "759")] {
        assert!(
            layout
                .declined
                .iter()
                .any(|remark| remark.object == name && remark.what.contains(page)),
            "{name}"
        );
    }
}
