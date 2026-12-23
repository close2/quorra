#!/usr/bin/env python3
"""The PDF/A blocking-issues document's instrument: every refusal, its documents, and the remedy it is given.

    python3 -I -B doc/pdfa-blocking-issues/rank.py <census.log> [--repository <dir>] [--render <quorra-transform>] [--table]

`<census.log>` is the `--nocapture` output of
`cargo test --profile gates -p pdf-archive-convert --test archive_corpus
the_shipped_profiles_list_what_real_producers_files_refuse_on -- --ignored --nocapture --exact`,
which converts pdf.js's test documents and `doc/corpora` under the two shipped profiles at PDF/A-2b
and PDF/A-4 and prints, per census line, every refusing requirement with its documents, and every
document the verb declined as a source.

It prints four tables:

1. the census lines as the test printed them;
2. every reason (kind, requirement, first 110 characters of the sentence) with `documents/alone` per
   census line, *alone* being the documents that reason is the only refusal of;
3. every proposed remedy of `doc/pdfa-blocking-issues.md` (`REMEDY` below maps each reason to one)
   with the same two figures per profile and target, then the order in which building them frees
   the most documents (greedy, `D-` and `X` rows never chosen: a defect is not a remedy and an
   exception is not built), and what is left;
4. the documents behind each remedy.

`--table` prints, instead, section 2 of `doc/pdfa-blocking-issues.md`: the remedies in the order
building them frees the most under `at-least-a-scan` at 2b (then those only part 4 reaches, in its
order), with documents freed at each part given the rows above, the documents each stops under
`as-shown`, and `STATUS` below, which says of each row what what is left of it needs. That section is
this command's output and is replaced by it, never edited by hand.

`--render <quorra-transform>` runs the render verb on page 1 of each document the verb declined as
a source, and files one the reader draws no page of under `X2-no-page-to-see` instead of
`R01-recovered-structure`: the owner's test is "if we can see the document", and the reader's own
answer decides it, not a list here. Without it every declined document is `R01`.

A refusal can hide one behind it: a document is counted under every reason its conversion reported,
and a reason a remedy would only then reach is not in the log. So a remedy's "frees" is the
population it would free if nothing new appeared behind it, which the remedy's own round measures.
"""

import collections
import os
import pathlib
import re
import subprocess
import sys
import tempfile

HEAD = re.compile(r"^(pdf\.js|corpora) profile (\S+) (PDF/A-\S+): (\d+) failing documents converted, "
                  r"(\d+) conforming, (\d+) refused, (\d+) unreadable")
ROW = re.compile(r"^ {4} *(\d+) (\S+) +(\S+): (.*)$")
DECLINED = re.compile(r"^ {4}(\S.*\.pdf): (.*)$", re.IGNORECASE)


def remedy(kind, site, why):
    """The remedy `doc/pdfa-blocking-issues.md` proposes for one reason, by its section's key."""
    if kind == "source-refused":
        return "R06b-the-other-part" if "header's version" in why else "R01-recovered-structure"
    if kind in ("output-fails", "no-decision"):
        return "D-defect"
    if site == "graphics/image-interpolation-is-off":
        return "R02-image-smoothing"
    if site == "graphics/device-cmyk-needs-a-default-a-blending-space-or-a-cmyk-output-intent":
        return "R05-press"
    if site == "fonts/font-programs-embedded" and kind == "unauthorised":
        return "R09-as-shown-font-losses"
    if site == "fonts/font-programs-embedded" and "machine's face this viewer drew" in why:
        return "R09-as-shown-font-losses"
    if site in ("fonts/embedded-programs-define-every-glyph-shown", "fonts/no-notdef-glyph-shown"):
        return "R03a-notdef-named"
    if site == "fonts/font-programs-embedded" and kind == "the-fence" and "names no glyph for" in why:
        return "R08-unembedded-font-photograph"
    if site in ("fonts/non-symbolic-truetype-differences-are-listed-names",
                                        "fonts/non-symbolic-truetype-program-maps-every-code",
                                        "fonts/symbolic-truetype-program-has-a-usable-cmap"):
        return "R11-truetype-route"
    if site == "fonts/cid-system-info-agrees-with-the-cmap":
        return "R10-font-refiling"
    if kind == "the-fence" and site in ("fonts/font-programs-embedded", "fonts/widths-agree-with-the-program") \
            and "same glyph" in why:
        return "R10-font-refiling"
    if site in ("graphics/only-operators-the-base-standard-defines", "graphics/inline-image-interpolation-is-off",
                "file-structure/hexadecimal-string-holds-only-digits", "graphics/no-transfer-function-in-a-graphics-state",
                "fonts/type3-glyph-procedures-state-their-width", "fonts/actual-text-states-no-private-use",
                "file-structure/bound-names-are-valid-utf8"):
        return "R03-photograph"
    if site in ("graphics/named-resources-are-defined", "graphics/content-streams-have-an-explicit-resources-dictionary"):
        return "R04-absent-resource"
    if site == "file-structure/file-header" and kind == "not-built-yet":
        return "R06a-header-written"
    if site == "file-structure/file-header" or (site.startswith("implementation-limits/") and kind == "not-this-target"):
        return "R06b-the-other-part"
    if site.startswith("implementation-limits/"):
        return "R03-photograph"
    if site == "file-structure/stream-filters-are-standard":
        return "R07-undecodable-stream"
    if site == "fonts/font-programs-embedded" and kind == "not-built-yet":
        if "directly inside the font dictionary" in why:
            return "R10-font-refiling"
        if "descendant names one of the Adobe" in why:
            return "R08b-cjk-pack"
        return "R08-unembedded-font-photograph"
    if site in ("fonts/font-programs-filed-by-their-format", "fonts/cid-to-gid-map-present",
                "fonts/descendant-fonts-holds-one-cidfont", "fonts/widths-agree-with-the-program",
                "fonts/font-dictionary-states-type-font", "fonts/simple-font-states-its-widths",
                "fonts/base-font-is-a-name", "fonts/font-dictionary-states-its-subtype"):
        return "R10-font-refiling"
    if site in ("fonts/truetype-codes-reach-glyphs-by-the-standard-route", "fonts/symbolic-truetype-states-no-encoding",
                "fonts/non-symbolic-truetype-uses-a-standard-encoding"):
        return "R11-truetype-route"
    if site == "graphics/spot-colourants-appear-in-the-colorants-dictionary":
        return "R12-spot-colourant"
    if site == "graphics/jpeg2000-uses-the-baseline-feature-set":
        return "R13-jpx-transcode"
    if site.startswith("metadata/"):
        return "R14-appended-page-composition"
    if site.startswith("embedded-files/"):
        return "R15-embedded-files"
    if site.startswith(("annotations/", "signatures/")) or site == "forms/need-appearances-absent-or-false":
        return "R16-annotations-and-forms"
    if site == "forms/no-xfa-key":
        return "X1-dynamic-xfa"
    if site in ("graphics/no-halftone-name", "graphics/no-overprint-mode-one-under-icc-cmyk"):
        return "R17-press-statements"
    if site == "file-structure/document-information-dictionary-holds-only-a-modification-date":
        return "R18-piece-info"
    return "UNMAPPED"


# What what is left of each remedy needs, and the records that built what is built: a judgement, not a
# count, so it is written here beside the rule that files a reason under the remedy.
# `built` means nothing is left to build (the figures are what the remedy leaves as it is meant to);
# `builds only` that what is left needs a build and no owner's word; `owner-blocked` that it needs one.
STATUS = {
    "R01-recovered-structure": ("builds only", "built: ADRs 2502, 2503, 2551, 2596, 2670; a document whose page 1 is past the end is X2 (A775); each left is refused by its own sentence"),
    "R02-image-smoothing": ("built", "ADR 2498"),
    "R03-photograph": ("builds only", "built under `at-least-a-scan`: A694, ADRs 2516, 2618, 2638, 2760, a Type 3 width on the pages reaching its font (ADR 2847), written into its procedure under both shipped profiles instead (A865, ADR 2907); a font name with the program the conversion embeds (ADR 2846); a lone delimiter where no operand stands (ADR 2859); a MediaBox restated in larger units (ADR 2888), and one with a side of no length as the box this viewer draws (ADR 3142); a Private Use `ActualText` an object states removed, and a transfer function's page photographed (ADR 2889); the pages reaching a font named in no UTF-8 photographed (ADR 3127); the operand cap an array left open by damage reached, baked in (ADR 3267); an image whose own bytes break its filter or stop short of its grid, baked in (ADR 3325); left, a page this reader does not draw whole, by its cause (ADR 2760); `as-shown` keeps ADR 2394's gate (A694 item 1)"),
    "R03a-notdef-named": ("builds only", "built: ADRs 2543, 2556, 2602, 2620, 2650, 2753, a Type 3 code outside FirstChar to LastChar (ADR 3110), a code an embedded CMap reads as invalid, by that CMap restated (ADR 3237); left, fonts other rows refuse first"),
    "R04-absent-resource": ("builds only", "built: ADRs 2500, 2522, 2523, 2746; left, a Type 3 font read differently per page and a spacing a later glyph stands on"),
    "R05-press": ("builds only", "A694 item 2: (a) built, ADR 2518; (b) built, ADR 2747; (c) built, ADR 2750: overprint mode 1 on a DeviceCMYK mark is ADR 1978's loss under the two shipped profiles; (d) built, ADR 3358: a mark blended in four components has its page photographed under `at-least-a-scan`; `as-shown` keeps ADR 1978's refusal (A694 item 1)"),
    "R06b-the-other-part": ("built", "ADR 2498: the two-target request; the figures are what a one-part request refuses; a `%PDF-3.x` source is written at 4 (ADR 2692); 6.1.13 in a content stream at 2b: an integer past the bound written as the real of its value (`475121`, ADR 3533), a value on a page photographed for another row answered by the photograph (ADR 3535), `content-as-drawn` answering none (ADR 3535); left, `150277`'s names and strings on a page no row photographs, and `027613` and `219789`, refused by name at section 5.1 for a content repair no rewrite writes out (ADR 3521)"),
    "R07-undecodable-stream": ("builds only", "built: ADR 2689; the `UnknownFilter` files' `%PDF-3.x` header, ADR 2692; an ICC profile written as the profile of the space it was drawn in (ADR 3211); a Table 349 value no packet can hold, answered by the rows' second step so the packet names the removal (ADR 3238); left, the seven files' header"),
    "R08-unembedded-font-photograph": ("builds only", "built under `at-least-a-scan`: A694, ADR 2516; a code on `.notdef` under a `glyf` face given an empty glyph by making the font symbolic (ADR 3125), and beside the file's own descriptor (ADR 3126); a program whose stream stops after every byte of it, written whole again (ADR 3256); a code on `.notdef` drawn from a machine's face held to the nothing it drew (ADR 3266); left, a page this reader does not draw whole, a code on `.notdef` beside a twin code; `as-shown` keeps its stop (A694 item 1)"),
    "R08b-cjk-pack": ("built", "ADR 2460: the census runs with the pack"),
    "R09-as-shown-font-losses": ("builds only", "`as-shown` only; ADR 2490: (c) decided; (b) built for a `glyf` face, ADR 2769, and an OpenType CFF face, ADR 2789; (a) built for a simple font, whole, ADR 2773, and for a collection's composite font, a glyf subset, ADR 2807, a CID drawn as nothing given an empty glyph, ADR 2824, and a descriptor read off the face, ADR 2825, and for an Adobe-Identity font, a CFF face too, ADR 2828, its glyph choice admitted, A832 and ADR 2829, and a damaged program the window draws nothing from written drawing nothing, ADR 2830; left, (a) an empty glyph's width the face's em cannot state and a simple subset, and (b) for a bare CFF program"),
    "R10-font-refiling": ("builds only", "built: a cut program (ADR 2636), a Type 1 program's widths (ADR 2685), a standard font's stated widths (ADR 2686), a mode 3 font's descriptor (ADR 2688), a glyf program under a CIDFontType0 (ADR 2716), a collection nothing reads (ADR 2717), a font written inside another object (ADR 2722), a code Annex D encodes twice in a glyf face (ADR 2723), in an embedded glyf program (ADR 3153) and in a shipped CFF face (ADR 3154), a CFF program under a TrueType dictionary (ADRs 3078, 3089), a Type 0 font naming no CIDFont (ADR 3109), a Type 1 program under a CIDFontType0 (ADR 3173), a descriptor inside a font with no program and its name as the program's (ADRs 3209, 3210); a CFF width a subroutine states is read where it occurs (ADR 3240); left, what another row refuses first"),
    "R11-truetype-route": ("builds only", "built: A694 item 3, ADR 2520; a font a photograph takes out of the file, and a page tree node's resources no page inherits (ADR 3193); a program the window refused, restated over the face it drew (ADR 3326); left, a font R10 or another row refuses first"),
    "R12-spot-colourant": ("builds only", "built for a PostScript calculator function (ADR 2690) and for a sampled one whose absent inputs land on samples (ADR 3337); left, one whose absent input falls between samples, refused until its loss is named (ADR 2490)"),
    "R13-jpx-transcode": ("built", "ADR 2694: the shipped profiles take ADR 1400's transcode; a bare codestream is kept in a JP2 file (ADR 2695); a space only the data states keeps its refusal"),
    "R14-appended-page-composition": ("builds only", "built: ADRs 2678, 2682, the second step under `at-least-a-scan` as a discard (ADR 3141), a schema described inside the producer's own container (ADR 3339); left under `as-shown`, each the file's own content refused by name (ADR 3463): a packet stating no filter over deflate bytes, and a packet holding a C0 control, whose character-by-character step is `at-least-a-scan`'s"),
    "R15-embedded-files": ("builds only", "built: ADR 2536; an associated file stating no media type given §14.13.2's application/octet-stream (ADR 3357); a tagged document's annotation marks outside its tree under `tagging-of-preserved-marks` (ADR 3509); left, an attachment drawn as pages in a tagged document, refused by its own sentence, and office files below 4f, which 4f admits (ADR 3463)"),
    "R16-annotations-and-forms": ("builds only", "built: a push button with no appearance dictionary (ADR 2751), an appearance dictionary stating no entry (ADR 2752), a signature widget answered as its rules were (ADR 2850), a hidden widget, a closed popup and an inert Invisible under the per-shape plan (ADR 2851), an appearance set in the stand-in for a `/DA` font `/DR` does not define (ADR 2858), a check box or radio button the window draws nothing for, its states written drawing nothing under `field-appearances` (ADR 3340), an annotation stating no Subtype and no appearance preserved as the nothing it drew, and one removal answering every subtype row (ADR 3359), a button whose states name no stream written drawing nothing in each under `field-appearances` (ADR 3461); a tagged document's preserved marks standing outside its tree as an artifact under `tagging-of-preserved-marks`, at 2b and part 4 (A1011, ADR 3509); left, `stand-in-face` unauthorised under `as-shown` (ADR 3463)"),
    "R17-press-statements": ("built", "ADR 2693: `at-least-a-scan` takes both discards `as-shown` takes, each named in the file's history"),
    "R18-piece-info": ("builds only", "built for one instant and under the three profiles taking the packet's date, ADR 2748; left, the stating profiles"),
    "X1-dynamic-xfa": ("exception", "CLAUDE.md's exclusion; §K.1"),
    "X2-no-page-to-see": ("exception", "the reader draws no page of it"),
    "D-defect": ("defect", "section 8: the converter's own, diagnosed rather than ranked"),
}


def table(per):
    """Section 2 of the document, as markdown: the build order under `at-least-a-scan`, and what is left."""
    a2, a4 = ("at-least-a-scan", "PDF/A-2b"), ("at-least-a-scan", "PDF/A-4")
    remedies = sorted({r for t in per for rs in per[t].values() for r in rs})
    order, chosen = [], []
    for target in (a2, a4):
        left = dict(per.get(target, {}))
        while True:
            best, freed = None, 0
            for rid in remedies:
                if rid in chosen or rid.startswith(("D-", "X")):
                    continue
                n = sum(1 for rs in left.values() if rs <= set(chosen) | {rid})
                if n > freed:
                    best, freed = rid, n
            if best is None:
                break
            chosen.append(best)
            order.append(best)
            for doc in [d for d, rs in left.items() if rs <= set(chosen)]:
                del left[doc]
        chosen = list(order)
    order += [r for r in remedies if r not in order]

    def frees(target, rid):
        upto = set(order[:order.index(rid) + 1])
        before = upto - {rid}
        docs = per.get(target, {})
        return sum(1 for rs in docs.values() if rid in rs and rs <= upto and not rs <= before)

    def stops(target, rid):
        return sum(1 for rs in per.get(target, {}).values() if rid in rs)

    print("| order | remedy | frees at 2b | frees at 4 | stops under `as-shown`, 2b / 4 | what is left needs | built by, and what is left |")
    print("|---|---|---|---|---|---|---|")
    for at, rid in enumerate(order, 1):
        status, note = STATUS.get(rid, ("unfiled", "no row of section 3 to 6 answers it"))
        shown = f"{stops(('as-shown', 'PDF/A-2b'), rid)} / {stops(('as-shown', 'PDF/A-4'), rid)}"
        # A defect is not a remedy and an exception is not built, so neither frees anything.
        freed = ("—", "—") if rid.startswith(("D-", "X")) else (frees(a2, rid), frees(a4, rid))
        print(f"| {at} | {rid} | {freed[0]} | {freed[1]} | {shown} | {status} | {note} |")


def parse(path):
    """Census line -> {'counts', 'reasons': [(kind, site, why, docs)], 'declined': [(doc, said)]}."""
    out, current, pending = {}, None, None
    for line in pathlib.Path(path).read_text(encoding="utf-8", errors="replace").splitlines():
        head = HEAD.match(line)
        if head:
            current = {"counts": head.group(4, 5, 6, 7), "reasons": [], "declined": []}
            out[(head.group(1), head.group(2), head.group(3))] = current
            pending = None
            continue
        if current is None:
            continue
        if pending is not None:
            docs = [d for d in line.strip().split(", ") if d]
            if len(docs) != pending[0]:
                sys.exit(f"{path}: {len(docs)} documents under a reason that counts {pending[0]}: {line[:80]}")
            current["reasons"].append((*pending[1:], docs))
            pending = None
            continue
        row = ROW.match(line)
        if row and not line.startswith(" " * 9):
            pending = (int(row.group(1)), row.group(2), row.group(3), row.group(4))
            continue
        declined = DECLINED.match(line)
        if declined:
            current["declined"].append((declined.group(1), declined.group(2)))
        elif line.startswith("test "):
            current = None
    return out


def draws_no_page(binary, repository, name):
    """Whether the render verb answers that `name` (found under pdf.js or corpora) has no page."""
    # The corpora are symbolic links into the main checkout, which `Path.rglob` does not follow.
    found = [pathlib.Path(directory, name) for root in ("doc/pdf.js", "doc/corpora")
             for directory, _, files in os.walk(pathlib.Path(repository, root), followlinks=True) if name in files]
    if not found:
        sys.exit(f"{name} is in the log and under neither doc/pdf.js nor doc/corpora")
    with tempfile.TemporaryDirectory() as scratch:
        run = subprocess.run([binary, "render", str(found[0]), "--pages", "1", "--dpi", "10",
                              "-o", str(pathlib.Path(scratch, "page.png"))],
                             capture_output=True, text=True, timeout=60, check=False)
    # Page 1 past the end is the same answer: `T02-03_006` states one page and holds none, and the
    # verb counts the pages it can open, not the ones the root states (doc/questions/A775, ADR 2670).
    said = run.stdout + run.stderr
    return run.returncode != 0 and ("has no pages" in said or "page 1 is past the end" in said)


def main():
    arguments = sys.argv[1:]
    if not arguments:
        sys.exit(__doc__)
    options = {}
    as_table = "--table" in arguments
    if as_table:
        arguments.remove("--table")
    for flag in ("--repository", "--render"):
        if flag in arguments:
            at = arguments.index(flag)
            options[flag] = arguments[at + 1]
            del arguments[at:at + 2]
    census = parse(arguments[0])
    if not census:
        sys.exit(f"{arguments[0]}: no census line; is it the real producers' census?")
    no_pages = {}
    per = collections.defaultdict(lambda: collections.defaultdict(set))  # (profile, target) -> doc -> remedies
    reasons = collections.defaultdict(lambda: collections.defaultdict(set))  # reason -> line -> docs
    for (corpus, profile, target), line in census.items():
        for kind, site, why, docs in line["reasons"]:
            key = (kind, site, why[:110])
            for doc in docs:
                reasons[key][(corpus, profile, target)].add(f"{corpus}:{doc}")
                per[(profile, target)][f"{corpus}:{doc}"].add(remedy(kind, site, why))
        for doc, said in line["declined"]:
            key = ("source-refused", "-", said[:110])
            reasons[key][(corpus, profile, target)].add(f"{corpus}:{doc}")
            rid = remedy("source-refused", "-", said)
            if "--render" in options and rid == "R01-recovered-structure":
                if doc not in no_pages:
                    no_pages[doc] = draws_no_page(options["--render"], options.get("--repository", "."), doc)
                rid = "X2-no-page-to-see" if no_pages[doc] else rid
            per[(profile, target)][f"{corpus}:{doc}"].add(rid)
    lines = list(census)
    if as_table:
        table(per)
        return

    print("== 1. the census lines (converted, conforming, refused, unreadable; declined)")
    for key in lines:
        print(f"   {' '.join(key)}: {', '.join(census[key]['counts'])}; declined {len(census[key]['declined'])}")

    print("\n== 2. every reason, documents/alone per census line")
    print("   lines: " + " | ".join(" ".join(k) for k in lines))
    by_doc = collections.defaultdict(lambda: collections.defaultdict(set))
    for key, by in reasons.items():
        for line, docs in by.items():
            for doc in docs:
                by_doc[line][doc].add(key)
    ranked = sorted(reasons.items(), key=lambda item: (-len(set().union(*item[1].values())), item[0]))
    for key, by in ranked:
        cells = [f"{len(by[l])}/{sum(1 for d in by[l] if by_doc[l][d] == {key})}" if l in by else "-" for l in lines]
        print(f"   {len(set().union(*by.values())):>4} {' '.join(cells)}  {remedy(*key)}  {key[0]} {key[1]}: {key[2]}")
    unmapped = [key for key in reasons if remedy(*key) == "UNMAPPED"]
    if unmapped:
        print(f"   UNMAPPED: {len(unmapped)} reasons no section of the document answers: {unmapped}")

    print("\n== 3. every remedy, documents/alone per profile and target")
    targets = sorted(per)
    remedies = sorted({r for t in targets for rs in per[t].values() for r in rs})
    for rid in remedies:
        cells = [f"{sum(1 for rs in per[t].values() if rid in rs)}/{sum(1 for rs in per[t].values() if rs == {rid})}"
                 for t in targets]
        print(f"   {rid:<32} " + "  ".join(f"{' '.join(t)} {c}" for t, c in zip(targets, cells)))
    for profile in sorted({t[0] for t in targets}):
        sets = [set(per[t]) for t in targets if t[0] == profile]
        print(f"   {profile}: refused or declined at every target {len(set.intersection(*sets))}, "
              f"at one at least {len(set.union(*sets))}")
    for target in targets:
        left, chosen = dict(per[target]), []
        print(f"   built in this order under {' '.join(target)}, of {len(left)} refused or declined:")
        while True:
            best, freed = None, 0
            for rid in remedies:
                if rid in chosen or rid.startswith(("D-", "X")):
                    continue
                n = sum(1 for rs in left.values() if rs <= set(chosen) | {rid})
                if n > freed:
                    best, freed = rid, n
            if best is None:
                break
            chosen.append(best)
            for doc in [d for d, rs in left.items() if rs <= set(chosen)]:
                del left[doc]
            print(f"      +{best}: frees {freed}, {len(left)} left")
        rest = collections.Counter(" + ".join(sorted(rs)) for rs in left.values())
        print(f"      left: {dict(rest)}")

    print("\n== 4. the documents behind each remedy")
    for rid in remedies:
        docs = sorted({d for t in targets for d, rs in per[t].items() if rid in rs})
        print(f"   {rid} ({len(docs)}): {', '.join(docs)}")


if __name__ == "__main__":
    main()
