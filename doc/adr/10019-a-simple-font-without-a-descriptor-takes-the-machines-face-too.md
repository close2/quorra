# 10019 — A font that states no descriptor takes the machine's face too

Status: accepted, 2026-12-24. Context: ISO 32000-2 §9.6.2.2, §9.8.1 and Table 120; ADRs 10018, 2773, 3209. Code:
`crates/pdf-archive-convert/src/fonts/described/from_machine.rs`. Tests: `tests/archive_machine_face_renamed.rs`.

The route that writes a machine's face (ADR 2773) began from the font's descriptor, because that is where the program is
referred to. A font that states none was handled by another route, which knew only the faces this program ships. Under ADR
10018 that would have made the choice of face turn on an entry that says nothing about faces.

**Decision.** Where a simple font states no descriptor and the window drew it from a machine's face, the converter writes the
descriptor from that face, with the measurements the shipped faces' descriptors are written from, and embeds the program by the
same route and the same proof as for a font that has one. The widths stay the file's. Where the licence or the form bars the
face, the route for shipped faces follows, under the same conditions as ADR 10018's.

**Not taken**: stopping at such a font. The window drew it, and every value Table 120 requires can be read from the face.
