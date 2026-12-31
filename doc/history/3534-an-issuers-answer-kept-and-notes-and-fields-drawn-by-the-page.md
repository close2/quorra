# 3534 — An issuer's answer kept while it is in force, and notes and fields drawn by the page

2026-12-31, `pdf-viewer-lane5`, `round-3534`, from 88d7e0dbe, with the seventh train (49fcf2dde) and c191fd3b7 merged into it.

- **The join** of round 3530 with the seventh train: the body of the eighth.
- **M12**: what an issuer answered about a certificate is kept until the issuer's own next one is due, where files are remembered; it is used before a word is said, and the line names its day
  ([ADR 11523](../adr/11523-an-issuers-answer-is-kept-while-it-is-in-force.md)).
- **M4's second tick**: *Notes and fields become part of the page*, in *Save a Clean Copy…* and as `quorra-transform clean --notes-into-pages`. Each is drawn by its page's content with the picture it
  already shows; one that would look different on the screen or on paper stays and is counted by its reason
  ([ADR 11524](../adr/11524-notes-and-fields-become-part-of-the-page-by-their-own-pictures.md)). Copies with and without the tick were compared page by page over about 11 000 files of the corpora.
- **Four finds in the photographs of the first Windows run**, all mended: a dialogue's button cut in its middle now wraps; the line after *Go On* says that the change was made, and a refusal
  uses the word the button has, in every window; the keyboard's frame no longer cuts a tick's box; and in the settings, *Down* and *Tab* pressed quickly reach the first row, which a fast person could have
  missed too. The check asks for each. The second Windows run had not taken place when this was written.
- **A test red under `cargo test` alone**, and so in CI and not here: it took the number a caller holds for the viewer's own name of the document. The first counts through the whole process, which
  `cargo nextest` gives each test for itself.
- **Read again whole**: the signature and the form-field walks, each with a sentence added, and the stages of the three others whose files changed.

**Seen and left.** The moment a certificate is judged at is fixed when trust is read, so a list the issuer writes later than that is called out of date. And a reader's own step, which takes a clip that
cuts nothing off an annotation's appearance but not off a form drawn by `Do` (ADR 0165), makes the edge of a letter differ in a few pixels between the two.

**Gates.** `cargo nextest` over eleven crates (`pdf-transform`, `quorra-transform`, `pdf-archive-convert`, `pdf-signature` and the viewer's): 8068 run, 8067 passed; the other counted four ticks where there are now
five, and passes since. `viewer-ffi`'s unit tests under `cargo test`: 275 passed, four times. `pdf-model` under the gates profile: 4238 passed, and its five walks over the tracked corpus. `cargo fmt`, clippy over the
workspace with `-D warnings`, rustdoc of the five changed libraries, the check of the fuzz targets, `pdf-script` with its engine, the Windows lint and `tools/dotnet-check.sh`: exit 0. `launch_path`, counted: exit 101 on the
two rows of `doc/questions/Q2949` alone, both under their bands. Conformance without its records: 610 passed; `--test records` after this was written.
