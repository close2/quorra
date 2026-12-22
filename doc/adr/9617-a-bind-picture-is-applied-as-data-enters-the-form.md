# 9617 — A bind picture is applied as data enters the form

Session 3190. Status: **accepted**, built in `crates/xfa-form/src/merge.rs` (`canonical`). Context: review 3169's X08;
XFA 3.3 pages 176, 527 and 1157; ADRs 2434 and 2451, the writer's half.

Page 176: "When data is copied into the Form DOM the bind picture is used to convert it into canonical format". Only
the writer read the picture, so a saved value came back as the formatted text.

- The picture is the container's own, or the one a configuration's `transform` gives data of the node's name (page
  527). The locale is the container's prevailing one.
- Data that does not match its picture is taken as written: page 527 says the picture then has no effect. A picture
  this program does not read is declined by name and the data taken as written.
- **Names.** Page 176 calls what the form holds canonical and what the data holds formatted. Page 527 names the two
  properties of a field, `rawValue` and `value`, the other way about. Page 176 is followed, because pages 164 and 1157
  define canonical form as what a picture's input parse gives.
- **Not converted**: rich text, which is markup and not data a picture describes, and an empty value.
- A merge is therefore given the configuration's pictures and the form's locales (`MergeOptions::new`). The locale set
  is read only where some bind picture is stated.

Left: `bindItems` compares an item's stored text as written with a field's converted value.
