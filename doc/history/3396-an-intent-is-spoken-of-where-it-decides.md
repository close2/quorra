# 3396 — An intent is spoken of where it decides something, and a name is the producer's

2026-12-27, `pdf-viewer-audit3396`, `round-3396` at `8bac795fb`. A reading-and-fixing round. ADRs 10522 to 10528. Findings 3394-C01 to C07
and 3171-G05.

- **A wrong check value no longer loses an output intent.** Its profile is used where its stream decodes to the end, and that is said
  ([ADR 10522](../adr/10522-an-intents-profile-under-a-wrong-check-value-is-used.md)).
- **A page is told of its intent only where it paints a colour the intent decides**
  ([ADR 10523](../adr/10523-a-page-is-told-of-its-intent-where-the-intent-decides-a-colour-it-paints.md)). A page that lost nothing is whole
  for a redaction and for the converter's pictures.
- **A refused default space is said at `g`, `rg` and `k` as at `cs`**, and a redaction still measures a glyph painted so
  ([ADR 10524](../adr/10524-a-default-space-that-is-refused-is-said-at-every-operator.md)).
- **An alternate is held by the dictionary that named it**
  ([ADR 10525](../adr/10525-an-alternate-is-held-by-the-dictionary-that-named-it.md)).
- **A resource named `/RGB`, `/G` or `/CMYK` is the resource**
  ([ADR 10526](../adr/10526-a-resource-named-as-an-inline-images-colour-space-is-the-resource.md)).
- **The converter names a grey that moves**, and finds the family of a profile it cannot read from what the file paints where its header and
  `/N` do not say ([ADR 10527](../adr/10527-a-supplied-profile-that-moves-a-colour-is-a-loss.md),
  [ADR 10528](../adr/10528-the-family-of-an-unread-destination-profile.md)).
- **Question.** None. Q2891 and ADR 10529 are unused.

**Gates.** The round's own runs were named ones in the shared slot. On the tree that joins the waiting trains (round 3456): clippy over the workspace with warnings as errors exit 0, the Windows
lint exit 0, the fuzz targets exit 0; the tests of eighteen crates, 13 956 run, three red ones mended there and green, and the 226 of GTK that want a
display green under one. No walk ran there.
