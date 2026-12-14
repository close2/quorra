# 2881 — A script's launch and submit ask the link's question, and a restart keeps the document's levels

Lane 6 (audit), in `pdf-viewer-lane6`, branch `round-2881` from `main` at `f927be1d6`. Audit queue Q024: review
2316's R06, checked open on this base (both rows Excluded in `surface.rs`) before it was fixed; then round 2877's Left 2.

**R06 (ADR 7253).** A193's answer 4 is built. `app.launchURL`, `this.getURL` and `this.submitForm` leave the Tier 2
table and record a `ScriptEdit` (`Launch`, `Submit`; script wire version 16) from `pdf-script/src/engine/requests.rs`;
the worker connects to nothing. The view state holds them as `ScriptRequest`s (at most four; a fifth is said), and
after each command, and before a closing document goes, `viewer-core`'s `carry_out_script_requests` raises each as
the action it stands for: `Event::OpenUri`, or the submit-form composition with its XFA events and `Event::Submit`,
each said first. Every host then decides it at its existing link or submission level; no host changed, and
`quorra-confined` keeps scripts pinned `off`. Arguments read from Adobe's reference at `ab3b42a7`: `getURL`'s
`bAppend` counts false without Web Capture; a `file` or `javascript` URL is refused by name (privileged only);
`submitForm`'s format priority and flags onto Table 240, `XDP`/`XML`/`XFD` refused by name, and the arguments Table 239
cannot state said. RFC 0008 section 4.3's two rows say it is built. Tests: `pdf-script` fixtures (five, replacing the
two refusals) and the wire round trip; `viewer-core` `tests/script_requests.rs` (three, a stand-in runner);
`viewer-confined` `tests/script_requests.rs` (four, the real worker in process and through the confined viewer: the
requests arrive, none at scripts `off`, and each of the four link levels and four submission levels — refuse says and
opens nothing, ask asks, warn opens and warns, open/send carries it out).

**The restart carry (ADR 7254).** `Host::died`'s restart arm keeps the document scope's departures, and the reopened
document's `Opened` takes them back and sends `Command::Restrict(RestrictionScope::Document(..))` to the new worker;
the next document opens at the window's levels. Test: `permissions::tests::a_restart_carries_the_documents_departures_to_the_new_worker`.

**Queue.** 2316-R06 FIXED r2881 (ADR 7253; the tests above). Q024 is closed; the next audit is Q026
(2320-L03/L04/L05). No ledger row changed (§12.6.4.8, §12.7.6.2 stay `implemented`). No owner audit file edited.

**Teaching.** Re-read whole: the form walk's whole walk and stages 3–6, the page walk's stage 7, the signature walk's
stage 5, the text-copy walk's stage 5. The form walk's stage 4 now names the two requests (ADR 7253); the rest stand.

**Gates.** `final.sh` over the touched crates, every reverse dependency of `pdf-script` and `viewer-core`, and
`pdf-archive-convert`, stamps equal: fmt 0, clippy 0, bins 0, windows 0, nextest 0 (7341 of 7341), clippy_engine 0,
nextest_engine 0 (282 of 282; `engine` on `pdf-script` and the worker alone — across the whole set it puts
`serde_json` into `viewer-accessibility`'s and `viewer-qt`'s tests, which then infer no `[]`: the first run's clippy
and nextest 101), audit-diff 0 and 0 (failed 0, expected 0), doc 0, fuzz 0, conformance 100 (the placeholder alone).
The first run's walks, on a source differing only in a teaching sentence and this record: corpus 0, raster_golden 0,
drawn_while_read 0, script_corpus 0. Conformance reran on this record: 0 (540 of 540).

**Left.** (1) Q026. (2) `this.print` under the Print restriction stays Q1157's.
