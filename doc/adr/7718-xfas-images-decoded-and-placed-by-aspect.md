# 7718 — XFA's images decoded and placed by their aspect

Session 2939. Status: **accepted**. Context: ADRs 4294, 4410 and 7685, `doc/todo/78` section 4b.
It reads XFA 3.3 pages 54, 750–751 and 1513, and moves no ISO 32000-2 ledger row.

## What is built

- **The template** reads an `image` — `aspect`, `contentType`, `href`, `transferEncoding` and its
  data — under a `draw`'s `value` (`Draw::image`) and a field's (`Container::image`).
- **The layout** places a `draw`'s image in its content region less a caption, and an
  `imageEdit` field's value, read as its template's `image` describes, in the widget's margined
  region (`Node::image`). Page 54 makes `w` and `h` mandatory for an image and lets the
  processor "default the value to 0" where one is absent; this layout does, so an unsized image
  is no longer declined (ADR 4410's decline is lifted on that sentence).
- **The conversion** (`pdf_model::xfa::generated::drawing::picture`) decodes the data — base64 by
  default, the bytes as they stand for `none` — and draws it under `aspect`: `fit`, `none`,
  `width`, `height` and `actual` as page 750 states each. What is not drawn is reported in
  `Converted::unpainted` and `Generated::unpainted`, each with its node and its reason.

## Decisions

- **The kind is read from the data's signature before `contentType`**, which page 751 permits
  ("the application is free to override the supplied value if upon examining the image data it
  determines that the image data is of a different type").
- **JPEG through the confined worker** every `DCTDecode` image takes (`pdf_sandbox::decode`);
  **PNG through the `png` crate**, in process, under a byte budget of `MAX_SAMPLES` four-byte
  samples. `png` was already the workspace's PNG decoder (`print-job`, `pdf-archive-convert`) and
  `pdf-model`'s for its tests; it is safe Rust, so the untrusted-input rule holds. Its cost: one
  more normal dependency of `pdf-model`.
- **Refused by name**: an `href` — page 751 leaves the schemes to the implementation, and the
  renderer opens no path and no connection, so an external image is never fetched; a `package`
  encoding, which the page does not define; a four-component JPEG, whose colours the XFA image
  states no space for; every other kind (GIF, TIFF, BMP, …), by its `contentType`.
- **Choices**: an image is placed at its region's top-left corner (the page states no alignment)
  and not clipped (page 750: a `width` or `height` image "may overflow"); `actual` reads the
  dimensions at the resolution the image states — a JFIF density or a PNG `pHYs` — and at one
  sample a point where it states none.
