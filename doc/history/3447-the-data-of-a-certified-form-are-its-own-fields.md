# 3447 — The data of a certified form are its own fields, and a link tells all it does

2026-12-27, `pdf-viewer-audit3447`, `round-3447` on `ae9868a19`. ADRs 10717 and 10718; 10602, 10603, 10604, 10606 and 10607 corrected in place.
Findings 3445-C01 and C03 to C08. 3445-C02 is another round's.

The values from which a certified XFA form's data are made again come from the fields the interactive form leads to, and a field of which the
file says two things gives none. An object that only looks like a field gave a foreign value a way past the certification. Six more ways of the
same kind were found and closed; ADR 10717 lists each with what the program said and says.

A link tells every action of its chain, that it sends the form and where, that it runs a script, and that it opens an embedded file or another
file's article. A name the document chose stands between marks it cannot close.

A launch over unsaved edits asks for its file. A note retyped past the page's allowance of words shows the new words. A small line close under a
title keeps its line break wherever it ends.

Left: a widget's appearance that draws another text than its field's value is told by nothing, with data or without. This program's save of one of
two fields that share a data value leaves the other's `/V` as it was, and the comparison now reports that save. Quorra's own sidebar has no test
of the row that ends its list of files.

**Gates.** Built through the shared slot only; no whole suite, walk, conformance run or rustdoc. Nine of the ten new tests of the certified form are red on the
base; the tenth, a value in an object stream, was right before. Each case of them was also run on the base without stopping, which is what ADR 10717's
table rests on. The tests of the launch, the retyped note and the two line breaks are red on the base, that of the marks too, and the files panel's row
is red with its two calls taken out. The tests of a link's further acts need the new type; the base was printed instead. All are green on the
draft, with `forms_suite` and `signatures` whole. Red in the slot for want of the submodules, the standard's files, `pdftotext` or a current sandbox worker, and not run elsewhere:
two tests of `viewer-host`, two of `annotations_suite`, seven of `text_suite`, one of `text_extraction`. Clippy with warnings as errors is clean on
`pdf-model`, `pdf-signature` and `viewer-core`; it stops at two of the base's lines in `viewer-confined`, so `viewer-accessibility` and `viewer-host` were only linted without that.
On the tree that joins the waiting trains (round 3456): clippy over the workspace with warnings as errors exit 0, the Windows
lint exit 0, the fuzz targets exit 0; the tests of eighteen crates, 13 956 run, three red ones mended there and green, and the 226 of GTK that want a
display green under one. No walk ran there.
