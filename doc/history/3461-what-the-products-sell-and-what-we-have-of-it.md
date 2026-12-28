# 3461 — What the products sell, and what we have of it

2026-12-28, `pdf-viewer-product3461`, reading only: the products' own pages, help and reviews, and our code. No source changed, nothing installed.

- **Written.** [`doc/products/selling-features.md`](../products/selling-features.md) has the products and the table of features,
  [`selling-features-how.md`](../products/selling-features-how.md) how each works in the window and goes wrong,
  [`selling-features-sources.md`](../products/selling-features-sources.md) every page behind it. ADRs 10950 to 10990 propose one answer for each feature.
- **Found.** Our gap is the window more than the machinery: replies to comments, removal of content, merging, encryption and the archive check are built, and
  no menu names them. Missing altogether are comparison, recognition of text, a list of comments, reading aloud, a dark page, search over folders and kept settings.
- **Answered no**, with reasons: a service for forms, a printer, making portfolios, rights services, 3D, connections to clouds, phones for now, plug-ins, a built-in assistant.
- **Left.** The ADRs say `proposed` and name no question, as the brief asked; the plan's question gives them one. The menus are 3458's, editing 3459's, signing 3460's, the tools 3462's.

**Gates.** Conformance, once, under the bound: 609 passed, 3 red, exit 101. `adr_status` is red for these ADRs, which are `proposed` and name no question to the owner;
`teaching`'s stamps were red before, as 3456's record says; `records` read this paragraph before it was written, and alone afterwards exits 0. No other gate was run: no source changed.
