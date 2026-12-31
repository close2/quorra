#!/usr/bin/env bash
#
# Seed every fuzz target's corpus from what this disk holds, into `<root>/<target>` (default
# `fuzz/corpus`, which is gitignored, so a clone starts with none).
#
#   fuzz/seeds.sh [<root>] [<target>...]      every target, or the ones named
#   fuzz/seeds.sh check [<target>...]          is the corpus on disk stale? (below)
#
# A first word that is a target's name is that target, for the default root: a root of that name is
# written `./<name>` (ADR 11458).
#
# A target fuzzed from nothing does not reach what it exists for — libFuzzer will not invent a
# JPEG 2000 box, a JBIG2 segment header or a cross-reference table that agrees with its objects
# (ADR 0742) — so every target has a recipe, and **the recipe is this file's `case` arm for it**.
# `tools/conformance/tests/fuzz_workspace.rs` fails on a file under `fuzz/fuzz_targets/` without
# one, beside its `doc/verify.md` line, so a new target arrives seeded (ADR 1439). The prose about
# a recipe — why a population is the one it is, what a seeder cannot see — stays under the target's
# line in `doc/verify.md`; the command is here.
#
# It walks `corpus-cache`, `doc/corpora` and `doc/pdf.js/test/pdfs`, which is a census over the
# corpus: run it behind the lock as a long run, which holds the second lane and never the first, so
# that however long the census takes a sibling's walk keeps the first lane (ADR 1756) —
# `tools/bounded.sh --lock --long --round <session> -- fuzz/seeds.sh fuzz/corpus <target>` — and as
# a large walk on the first lane for `jbig2` and `jpx`, whose seeding and `check` peaked at 5.34 to
# 5.55 GiB, within half a gibibyte of the second lane's kill, where every other target's peaked at
# 1.29 GiB or less (ADR 1710):
# `tools/bounded.sh --lock --round <session> --tree 12 -- fuzz/seeds.sh check jbig2 jpx`. `-L`
# because a worktree's corpora are symbolic links into the main checkout.
#
# **Every recipe over those documents keeps one seed per shape** (ADRs 1559, 1571): the population
# is some ninety thousand files and 126 GB, and kept whole each recipe wrote tens of thousands of
# seeds and gigabytes. A seeder searches a document's memory map for the name its target needs
# before reading it, and keeps the smallest seed of each shape it states beside the reason — the
# shape being what the target's code branches on. `--every`, given to a seeder, writes the
# population whole, which is what a shape is proved against.
#
# **`check` says whether the corpus on disk is stale**, and writes nothing there. A seeded corpus
# goes stale with nothing failing — a seeder learns a new route, a target grows a branch — and a
# campaign started on it spends its clock rediscovering what fresh seeds hand over at once
# (trap 107). So `check` seeds the target afresh into a scratch directory beside the build output,
# asks libFuzzer for its `INITED cov` — the coverage the corpus gives before one mutation — once
# over the disk corpus and once over the fresh seeds, each a `-runs=0` pass with the limits
# `doc/verify.md` gives the target, and prints both. It says **stale** when the fresh seeds reach
# more edges than the disk corpus by more than `STALE_MARGIN_PERCENT` of the fresh figure
# (`margin` below says why that much), and then what a re-seed would add and where. Each pass
# names the disk corpus *second*, behind an empty scratch directory, because libFuzzer writes what
# it keeps into the first directory it is given: the owner's corpus is read and never written.
# A census like the rest, so behind the lock. ADR 1559.

set -eu -o pipefail

here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
tree=$(cd -- "$here/.." && pwd)

targets() {
    awk '/^\[\[bin\]\]/ { want = 1; next }
         want && /^name *= *"/ { gsub(/^name *= *"|"$/, ""); print; want = 0 }' "$here/Cargo.toml"
}

# Whether `$1` is a target's name.
is_target() {
    case " $(targets | tr '\n' ' ') " in *" $1 "*) return 0 ;; *) return 1 ;; esac
}

if [ "${1:-}" = check ]; then
    mode=check
    shift
else
    mode=seed
    root=$here/corpus
    if [ $# -gt 0 ] && ! is_target "$1"; then
        root=$1
        shift
    fi
    mkdir -p "$root"
fi
export PYTHONDONTWRITEBYTECODE=1

# Every document on this disk, NUL-separated, for the seeders that read the list on standard input.
documents() {
    find -L "$tree/corpus-cache" "$tree/doc/corpora" "$tree/doc/pdf.js/test/pdfs" \
        -name '*.pdf' -print0 2>/dev/null || true
}

# Where cargo puts this workspace's build output, which a worktree names in `.cargo/config.toml`.
built() {
    (cd "$tree" && cargo metadata --format-version 1 --no-deps \
        | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')
}

counted() { echo "seeds.sh: $(find "$root/$1" -maxdepth 1 -type f | wc -l) $1 seeds in $root/$1"; }

seed() {
    local t=$1
    mkdir -p "$root/$t"
    case $t in
    # `seed_page.py`'s recipe: each of these reads a file, tokenises one or parses its objects,
    # and each keeps the smallest document (or object) of each shape the script states.
    page | document | serialize | lexer | object | linearize | assembly)
        documents | python3 "$here/seed_page.py" "$t" "$root/$t" - > /dev/null
        # Review 2307's budget files and review 2326's reader shapes, which no document on the
        # disk states (ADRs 3949, 3950, 4015 to 4018).
        if [ "$t" = document ] || [ "$t" = assembly ]; then
            cp --update=none "$tree"/crates/pdf-syntax/tests/hostile/*.pdf "$root/$t/"
        fi
        # `page` alone has two more seeders, for what no document states: the four nested content
        # streams past the memo's allowance, and `/W` ranges 65 536 CIDs wide (`doc/verify.md`
        # under `page`).
        if [ "$t" = page ]; then
            python3 "$here/seed_nested_content.py" "$root/$t" > /dev/null
            python3 "$here/seed_widths.py" "$root/$t" > /dev/null
        fi
        # Review 3170's files, whose objects contain or repeat themselves, for the two of these
        # targets that reach their readings.
        if [ "$t" = page ] || [ "$t" = document ]; then
            python3 "$here/seed_self_containing.py" "$t" "$root/$t"
        fi
        ;;
    # What a person does to an open document: the files whose threads, geometry, names and values
    # hold themselves, beside one document of each structure (review 3170's C12 to C15).
    edits)
        documents | python3 "$here/seed_page.py" "$t" "$root/$t" - > /dev/null
        python3 "$here/seed_self_containing.py" "$t" "$root/$t"
        ;;
    # The PDF/A validator's: the whole-document shape `document` keeps, over the population and
    # veraPDF's test suite, whose files are what a validator is asked about and whose failures
    # each state one departure from ISO 19005 (review 2366, Z08).
    archive)
        { documents; find -L "$tree/doc/veraPDF-corpus" -name '*.pdf' -print0 2>/dev/null || true; } \
            | python3 "$here/seed_page.py" "$t" "$root/$t" - > /dev/null
        ;;
    # One object out of a document each, in the framing each target reads.
    xmp | cmap | ccitt | variable_text)
        documents | python3 "$here/seed_streams.py" "$t" "$root/$t" -
        ;;
    # And, for the public-key handler, the dictionary of a copy `quorra-transform protect` wrote for
    # `enveloped`'s two test certificates, of which this target holds the elliptic-curve one's key.
    crypt)
        documents | python3 "$here/seed_streams.py" "$t" "$root/$t" -
        cp --update=none "$tree"/crates/pdf-syntax/tests/public_key_witnesses/written.encrypt "$root/$t/"
        ;;
    # Every font target takes, beside the programs a corpus holds, the ones written to cost out of
    # all proportion to their size, which no corpus does (`seed_hostile_fonts.py`).
    sfnt | cff_write | type1_write)
        documents | python3 "$here/seed_streams.py" "$t" "$root/$t" -
        python3 "$here/seed_hostile_fonts.py" "$t" "$root/$t"
        ;;
    # `cff_conformance` skips the three request bytes `cff_write` reads, so it takes that
    # target's seeds: every embedded bare CFF program, one of each header and length.
    cff_conformance)
        documents | python3 "$here/seed_streams.py" cff_write "$root/$t" -
        python3 "$here/seed_hostile_fonts.py" "$t" "$root/$t"
        ;;
    # `type1_conformance` reads `type1_write`'s two request bytes as the division it judges, so it
    # takes that target's seeds: every embedded Type 1 program, one of each shape.
    type1_conformance)
        documents | python3 "$here/seed_streams.py" type1_write "$root/$t" -
        python3 "$here/seed_hostile_fonts.py" "$t" "$root/$t"
        ;;
    # `type1_program` skips the two request bytes `type1_write` reads, so it takes that target's
    # seeds: every embedded Type 1 program, one of each shape.
    type1_program)
        documents | python3 "$here/seed_streams.py" type1_write "$root/$t" -
        python3 "$here/seed_hostile_fonts.py" "$t" "$root/$t"
        ;;
    # §7.4's filters, each one's encoding of a few payloads under each predictor; ISO 19162's Well
    # Known Text; ISO 8601's representations and their near misses. All three are built, not found.
    filters | geospatial_wkt | iso_8601) python3 "$here/seed_decoders.py" "$t" "$root/$t" ;;
    # A face of this machine's collections, and every other font on it wrapped as a collection's
    # one face (a `.ttc` is rare on a server and the wrapper is what the extractor reads).
    font_collection)
        find /usr/share/fonts -size -512k \( -name '*.ttf' -o -name '*.otf' -o -name '*.ttc' \) -print0 2>/dev/null \
            | xargs -0 -r python3 "$here/seed_decoders.py" "$t" "$root/$t"
        ;;
    # ICC.1's profiles: the ones the product ships and the corpora hold, behind the five bytes
    # `icc.rs` reads its rendering and colour from.
    icc)
        for f in "$tree"/data/icc/*.icc; do
            for head in '\x00\x80\x80\x80\x80' '\x81\x20\x90\x10\xf0'; do
                { printf "$head"; cat "$f"; } > "$root/$t/$(basename "$f" .icc)-$(printf "$head" | od -An -tx1 | tr -d ' \n')"
            done
        done
        ;;
    # `sfnt_conformance` reads an embedded TrueType or OpenType program as it stands, which is
    # what `sfnt`'s seeds are.
    sfnt_conformance)
        documents | python3 "$here/seed_streams.py" sfnt "$root/$t" -
        python3 "$here/seed_hostile_fonts.py" "$t" "$root/$t"
        ;;
    # §7.4.7 and §7.4.9: the codestreams of the documents naming either filter, in the framing
    # each target reads, written whole into a scratch directory beside the build output and then
    # the smallest of each shape `seed_codecs.py` states kept.
    jbig2 | jpx)
        (cd "$tree" && cargo build -q --release -p pdf-model --example image_codec_seeds)
        local every
        every=$(mktemp -d "$(built)/seeds-codecs.XXXXXX")
        documents | python3 "$here/seed_shape.py" naming JBIG2Decode JPXDecode \
            | xargs -0 -r "$(built)/release/examples/image_codec_seeds" "$every/jbig2" "$every/jpx" \
            > /dev/null
        python3 "$here/seed_codecs.py" jbig2 "$every/jbig2" "$root/jbig2"
        python3 "$here/seed_codecs.py" jpx "$every/jpx" "$root/jpx"
        rm -rf "$every"
        ;;
    # §7.4.8's frames: every `DCTDecode` stream of the documents, and the band modules' own
    # fixtures and review 2313's hostile codestreams (ADR 3952) under four band heights.
    jpeg_bands)
        documents | python3 "$here/seed_streams.py" "$t" "$root/$t" -
        for f in "$tree"/crates/pdf-model/tests/cut/*.jpg "$tree"/crates/pdf-model/tests/restart/*.jpg \
            "$tree"/crates/pdf-model/tests/hostile-dct/*.jpg; do
            for b in 0 1 3 7; do
                { printf "\\x0$b"; cat "$f"; } > "$root/$t/$(basename "$f" .jpg)-$b"
            done
        done
        ;;
    # The lossless JPEG 2000 writer's round trip (ADR 2470): a grey, a colour and an opacity head
    # over the deepest, a middling and the shallowest depths, each followed by pseudo-random samples.
    jpx_write)
        local head
        for head in '\x08\x08\x00\x00\x17' '\x46\x43\x01\x01\x13\x0b\x17\x10' '\x00\x00\x00\x02\x00\x00'; do
            { printf "$head"; head -c 4096 /dev/urandom; } \
                > "$root/$t/$(printf "$head" | od -An -tx1 | tr -d ' \n')"
        done
        ;;
    # The faces this machine offers, which is what `pdf_font::embed` writes into a document.
    embed)
        find /usr/share/fonts -size -128k \( -name '*.ttf' -o -name '*.otf' \) -print0 2>/dev/null \
            | xargs -0 python3 "$here/seed_embed.py" "$root/$t" > /dev/null
        python3 "$here/seed_hostile_fonts.py" "$t" "$root/$t"
        ;;
    # Readbacks that fold, decompose and carry marks, with needles typed against them.
    find) python3 "$here/seed_find.py" "$root/$t" > /dev/null ;;
    # Scripts shaped like XFA 3.3 chapter 25's examples and a form's usual calculations.
    formcalc) python3 "$here/seed_formcalc.py" "$root/$t" > /dev/null ;;
    # Forms whose calculations read one another: chains, cycles, fan-outs and refusals.
    formcalc_cascade) python3 "$here/seed_formcalc_cascade.py" "$root/$t" > /dev/null ;;
    # The meet's own test shapes and polygons on a sixteenth-pixel grid.
    meet) python3 "$here/seed_meet.py" "$root/$t" > /dev/null ;;
    # Small documents under each of RFC 0003's five write verbs.
    vfs_write)
        find -L "$tree/doc/pdf.js/test/pdfs" -name '*.pdf' -size -32k -print0 2>/dev/null \
            | xargs -0 python3 "$here/seed_vfs_write.py" "$root/$t" > /dev/null
        ;;
    # The UCD's bidirectional cases and cursive words.
    shaping) python3 "$here/seed_shaping.py" "$root/$t" ;;
    # One small file of each media container §13.2.4.3's judgement reads, built rather than found.
    media_container) python3 "$here/seed_media_container.py" "$root/$t" > /dev/null ;;
    # §12.7.8's FDF files, one per entry the reader handles, and §7.9.4's dates.
    forms_data) python3 "$here/seed_forms_data.py" "$root/$t" ;;
    # A field's one-call script, its value and a keystroke, each function under every argument shape.
    aform) python3 "$here/seed_aform.py" "$root/$t" ;;
    # A document's script at every site: each member the bridge carries and refuses, the library,
    # every budget at its number and one past it, and the malformed.
    script) python3 "$here/seed_script.py" "$root/$t" > /dev/null ;;
    # One request of every encoding and width §13.3 names, built rather than taken from a document.
    media_sound) python3 "$here/seed_media_sound.py" "$root/$t" > /dev/null ;;
    # The image worker's reply as the parent reads it: one answer of each kind, inline and through
    # the shared region, each beside a variant the parent refuses (review 2307, S12).
    sandbox_response) python3 "$here/seed_sandbox_response.py" "$root/$t" > /dev/null ;;
    # The movie and video wire's requests and replies, one message of each layout.
    media_wire) python3 "$here/seed_media_wire.py" "$root/$t" > /dev/null ;;
    # Runs of transport frames, at and past each bound the host reads a frame to.
    transport_frame) python3 "$here/seed_transport_frame.py" "$root/$t" > /dev/null ;;
    # Runs of the sound helper's orders and replies, built rather than taken from a device.
    sound_wire) python3 "$here/seed_sound_wire.py" "$root/$t" > /dev/null ;;
    # The font port's descriptions and identities, every family and collection and the ends of
    # Table 120's weights and widths.
    font_request) python3 "$here/seed_font_request.py" "$root/$t" > /dev/null ;;
    # `pdf_script::wire`'s encodings, taken out of the frames `script_wire`'s seeds hold them in
    # (so that is seeded into a scratch directory first) beside answers and finished runs built here.
    script_request)
        (cd "$tree" && cargo build -q -p pdf-script-worker --example wire_seeds)
        framed=$(mktemp -d)
        "$(built)/debug/examples/wire_seeds" "$framed" > /dev/null
        python3 "$here/seed_script_request.py" "$framed" "$root/$t" > /dev/null
        rm -rf "$framed"
        ;;
    # An MP4 file's sound track in each table form 14496-12 gives, built rather than fetched.
    media_mp4) python3 "$here/seed_media_mp4.py" "$root/$t" > /dev/null ;;
    # H.264's conformance bitstreams as elementary streams (the first byte 0 chooses that reading)
    # where `PDF_MEDIA_H264_STREAMS` names them, cut to their first 64 KiB: a fuzzer does not invent
    # a slice that decodes. The streams are fetched by `tools/fetch-h264-conformance.sh`, never
    # committed.
    media_h264)
        if [ -n "${PDF_MEDIA_H264_STREAMS:-}" ]; then
            for stream in "$PDF_MEDIA_H264_STREAMS"/*/*.{264,jsv,26l,avc,jvt}; do
                [ -f "$stream" ] || continue
                { printf '\0'; head -c 65536 "$stream"; } > "$root/$t/$(basename "$stream")"
            done
        fi
        ;;
    # A stream's frames as a worker that keeps the contract sends them, built rather than run.
    confined_stream) python3 "$here/seed_confined_stream.py" "$root/$t" > /dev/null ;;
    # An MP4 clip whose AAC the worker decodes: the built files above, and ISO/IEC 14496-26's own
    # streams where `PDF_MEDIA_MP4_STREAMS` names them, since a fuzzer does not invent AAC that
    # decodes past its first element. The streams are fetched and never committed.
    media_aac)
        python3 "$here/seed_media_mp4.py" "$root/$t" > /dev/null
        if [ -n "${PDF_MEDIA_MP4_STREAMS:-}" ]; then
            python3 "$here/seed_media_aac.py" "$PDF_MEDIA_MP4_STREAMS" "$root/$t" > /dev/null
        fi
        ;;
    # The script worker's wire both ways, written by the encoders the host and the worker use.
    script_wire)
        (cd "$tree" && cargo build -q -p pdf-script-worker --example wire_seeds)
        "$(built)/debug/examples/wire_seeds" "$root/$t" > /dev/null
        ;;
    # A server's answer to the form in `fetched_import.rs`: FDF naming its fields, and every XFDF
    # file the tests hold, each under the eight routes the first byte chooses (ADR 1527).
    fetched_import)
        python3 "$here/seed_fetched_import.py" "$root/$t" "$tree"/crates/pdf-model/tests/xfdf/*.xfdf \
            > /dev/null
        ;;
    # ISO 19444-1's files: every XFDF file the tests hold, one annotation subtype each.
    xfdf) cp --update=none "$tree"/crates/pdf-model/tests/xfdf/*.xfdf "$root/$t/" ;;
    # §12.8's ASN.1, by the routes each seeder's own header names.
    cms) documents | python3 "$here/seed_cms.py" "$root/$t" - ;;
    # RFC 3161's token: the CMS objects `cms` is seeded with, a document timestamp's among them
    # (review 2366, Z03).
    timestamp_token) documents | python3 "$here/seed_cms.py" "$root/$t" - ;;
    # A signed document's readers: the signed documents on the disk and the signature tests'
    # fixtures, one of each structure and set of signature entries (review 2366, Z03).
    signed_document)
        { documents; find -L "$tree/crates/pdf-signature/tests/fixtures" -name '*.pdf' -print0; } \
            | python3 "$here/seed_page.py" "$t" "$root/$t" - > /dev/null
        python3 "$here/seed_self_containing.py" "$t" "$root/$t"
        ;;
    # What the comparison of a signed file sends and is sent, for the finder's small samples.
    difference_wire)
        (cd "$tree" && cargo build -q -p pdf-difference-worker --example difference_seeds)
        "$(built)/debug/examples/difference_seeds" "$root/$t" > /dev/null
        ;;
    # A signed file changed after it was signed: the finder's own samples, but for the one of a
    # thousand pages, whose four megabytes would be most of what a campaign reads.
    what_changed)
        (cd "$tree" && cargo build -q -p pdf-difference --example changed_documents)
        "$(built)/debug/examples/changed_documents" "$root/$t" > /dev/null
        rm -f "$root/$t"/32-*
        ;;
    # The reader's open: one document of each structure and each set of entries read beyond page
    # one (review 2366, Z04).
    open) documents | python3 "$here/seed_page.py" "$t" "$root/$t" - > /dev/null ;;
    # A font program drawn as the loader reads it (review 2492, U16): the embedded programs
    # `sfnt`, `cff_write` and `type1_write` seed, each without its target's request bytes and
    # behind the one byte that selects its key — 0 `/FontFile`, 1 `/FontFile2`, 2 `/FontFile3` as
    # `/Type1C`, 3 `/FontFile3` as `/OpenType` (an sfnt opening `OTTO`).
    font_draw)
        framed=$(mktemp -d)
        for recipe in sfnt cff_write type1_write; do
            mkdir -p "$framed/$recipe"
            documents | python3 "$here/seed_streams.py" "$recipe" "$framed/$recipe" -
            python3 "$here/seed_hostile_fonts.py" "$recipe" "$framed/$recipe"
        done
        python3 -I - "$framed" "$root/$t" <<'PY'
import hashlib, os, sys
framed, out = sys.argv[1], sys.argv[2]
for recipe, skip in (("sfnt", 0), ("cff_write", 3), ("type1_write", 2)):
    for name in os.listdir(os.path.join(framed, recipe)):
        with open(os.path.join(framed, recipe, name), "rb") as seed:
            program = seed.read()[skip:]
        key = {"cff_write": 2, "type1_write": 0}.get(recipe, 3 if program[:4] == b"OTTO" else 1)
        framed_seed = bytes([key]) + program
        with open(os.path.join(out, hashlib.sha1(framed_seed).hexdigest()), "wb") as seed:
            seed.write(framed_seed)
PY
        rm -rf "$framed"
        ;;
    # A font's `/ToUnicode` CMap, found from the font's reference (review 2366, Z01).
    to_unicode) documents | python3 "$here/seed_streams.py" "$t" "$root/$t" - ;;
    # Rich text's markup and styles (Table 228, Table 177), as the rich text tests state them (review 2366, Z02).
    rich_text) python3 "$here/seed_rich_text.py" "$root/$t" > /dev/null ;;
    # §12.8.3.4.4's stored policy document under its three syntaxes; no corpus document stores one.
    policy_document) python3 "$here/seed_policy_document.py" "$root/$t" > /dev/null ;;
    revocation) documents | python3 "$here/seed_revocation.py" "$root/$t" - ;;
    # A SAML 2.0 assertion (ADR 2922): eight octets of instant, then an unsigned assertion with
    # conditions and an attribute statement, and the same carrying a signature with no key, so the
    # reader and section 5.4's reference check both run.
    saml)
        python3 -I -c 'import pathlib, sys
root = pathlib.Path(sys.argv[1])
head = "<saml:Assertion xmlns:saml=\"urn:oasis:names:tc:SAML:2.0:assertion\" ID=\"A1\" IssueInstant=\"2026-01-01T00:00:00Z\" Version=\"2.0\"><saml:Issuer>https://attributes.example</saml:Issuer>"
body = ("<saml:Subject><saml:NameID>signer@example</saml:NameID></saml:Subject>"
    "<saml:Conditions NotBefore=\"2026-01-01T00:00:00Z\" NotOnOrAfter=\"2027-01-01T00:00:00Z\"><saml:AudienceRestriction><saml:Audience>https://rp.example</saml:Audience></saml:AudienceRestriction></saml:Conditions>"
    "<saml:AttributeStatement><saml:Attribute Name=\"urn:oid:2.5.4.72\" NameFormat=\"urn:oasis:names:tc:SAML:2.0:attrname-format:uri\"><saml:AttributeValue>director</saml:AttributeValue></saml:Attribute></saml:AttributeStatement></saml:Assertion>")
signature = ("<ds:Signature xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\"><ds:SignedInfo><ds:CanonicalizationMethod Algorithm=\"http://www.w3.org/2001/10/xml-exc-c14n#\"></ds:CanonicalizationMethod>"
    "<ds:SignatureMethod Algorithm=\"http://www.w3.org/2001/04/xmldsig-more#rsa-sha256\"></ds:SignatureMethod><ds:Reference URI=\"#A1\"><ds:Transforms>"
    "<ds:Transform Algorithm=\"http://www.w3.org/2000/09/xmldsig#enveloped-signature\"></ds:Transform><ds:Transform Algorithm=\"http://www.w3.org/2001/10/xml-exc-c14n#\"></ds:Transform></ds:Transforms>"
    "<ds:DigestMethod Algorithm=\"http://www.w3.org/2001/04/xmlenc#sha256\"></ds:DigestMethod><ds:DigestValue>AAAA</ds:DigestValue></ds:Reference></ds:SignedInfo>"
    "<ds:SignatureValue>AAAA</ds:SignatureValue></ds:Signature>")
instant = (1782864000).to_bytes(8, "little")
(root / "unsigned").write_bytes(instant + (head + body).encode())
(root / "signed").write_bytes(instant + (head + signature + body).encode())' "$root/$t"
        ;;
    # ETSI TS 119 612's trusted list: eight octets of instant, then one list per territory class
    # (a Member State, `GB`, one outside the union) naming `x509_fixtures.rs`'s self-signed
    # certificate as a `CA/QC` service with a history instance, so the search's identity branch runs.
    trusted_list)
        python3 -I -c 'import base64, re, struct, sys
source = open(sys.argv[2]).read()
hexa = "".join(re.search(r"const CERTIFICATE: &str = \"(.*?)\";", source, re.S).group(1).split()).replace("\\", "")
identity = base64.b64encode(bytes.fromhex(hexa)).decode()
for territory in ("AT", "GB", "US"):
    service = ("<tsl:TSPService><tsl:ServiceInformation><tsl:ServiceTypeIdentifier>http://uri.etsi.org/TrstSvc/Svctype/CA/QC</tsl:ServiceTypeIdentifier>"
        "<tsl:ServiceName><tsl:Name>S</tsl:Name></tsl:ServiceName><tsl:ServiceDigitalIdentity><tsl:DigitalId><tsl:X509Certificate>" + identity +
        "</tsl:X509Certificate></tsl:DigitalId></tsl:ServiceDigitalIdentity><tsl:ServiceStatus>http://uri.etsi.org/TrstSvc/TrustedList/Svcstatus/granted</tsl:ServiceStatus>"
        "<tsl:StatusStartingTime>2024-01-01T00:00:00Z</tsl:StatusStartingTime></tsl:ServiceInformation><tsl:ServiceHistory><tsl:ServiceHistoryInstance>"
        "<tsl:ServiceTypeIdentifier>http://uri.etsi.org/TrstSvc/Svctype/CA/QC</tsl:ServiceTypeIdentifier><tsl:ServiceName><tsl:Name>S</tsl:Name></tsl:ServiceName>"
        "<tsl:ServiceDigitalIdentity><tsl:DigitalId><tsl:X509SKI>AAAA</tsl:X509SKI></tsl:DigitalId></tsl:ServiceDigitalIdentity>"
        "<tsl:ServiceStatus>http://uri.etsi.org/TrstSvc/TrustedList/Svcstatus/undersupervision</tsl:ServiceStatus>"
        "<tsl:StatusStartingTime>2020-01-01T00:00:00Z</tsl:StatusStartingTime></tsl:ServiceHistoryInstance></tsl:ServiceHistory></tsl:TSPService>")
    xml = ("<tsl:TrustServiceStatusList xmlns:tsl=\"http://uri.etsi.org/02231/v2#\"><tsl:SchemeInformation><tsl:TSLSequenceNumber>1</tsl:TSLSequenceNumber>"
        "<tsl:SchemeTerritory>" + territory + "</tsl:SchemeTerritory><tsl:ListIssueDateTime>2026-11-01T00:00:00Z</tsl:ListIssueDateTime>"
        "<tsl:NextUpdate><tsl:dateTime>2026-12-01T00:00:00Z</tsl:dateTime></tsl:NextUpdate></tsl:SchemeInformation><tsl:TrustServiceProviderList>"
        "<tsl:TrustServiceProvider><tsl:TSPInformation><tsl:TSPName><tsl:Name>P</tsl:Name></tsl:TSPName></tsl:TSPInformation><tsl:TSPServices>" + service +
        "</tsl:TSPServices></tsl:TrustServiceProvider></tsl:TrustServiceProviderList></tsl:TrustServiceStatusList>")
    open(sys.argv[1] + "/" + territory, "wb").write(struct.pack("<q", 1735689600) + xml.encode())' \
            "$root/$t" "$tree/crates/pdf-signature/src/x509_fixtures.rs"
        ;;
    # ETSI EN 319 412-5's QC statements: the extension value `qc_statement/tests.rs` writes from
    # the clauses' ASN.1 (clauses 4.2.1 to 4.2.3 and 4.3.3), and clause 4.2.4's countries.
    qc_statement)
        python3 -I -c 'import re, sys
source = open(sys.argv[2]).read()
stated = "".join(re.search(r"const STATED: &str = \"(.*?)\";", source, re.S).group(1).split()).replace("\\", "")
open(sys.argv[1] + "/stated", "wb").write(bytes.fromhex(stated))
open(sys.argv[1] + "/legislation", "wb").write(bytes.fromhex("3014301206060400" "8e46010730081302" "434813024e4f"))' \
            "$root/$t" "$tree/crates/pdf-signature/src/qc_statement/tests.rs"
        ;;
    # Every Rust source under `crates/` beside the documents, so that the fixture certificates are
    # found in whichever crate holds them; `tools/conformance/tests/fuzz_seeds.rs` counts them.
    x509)
        { documents; find -L "$tree/crates" -name '*.rs' -print0; } \
            | python3 "$here/seed_x509.py" "$root/$t" -
        ;;
    # §7.6.5's recipient lists: the one `EnvelopedData` each script-written public-key fixture
    # states as a hexadecimal string, the two lists of the copy `crypt` is seeded with, and the
    # reader's keys the witness tests hand over.
    enveloped)
        python3 -I -c 'import re, sys
data = open(sys.argv[1], "rb").read()
for at, found in enumerate(re.findall(rb"<([0-9A-F]{64,})>", data)):
    open(f"{sys.argv[2]}/written-{at}", "wb").write(bytes.fromhex(found.decode()))' \
            "$tree"/crates/pdf-syntax/tests/public_key_witnesses/written.encrypt "$root/$t"
        for pdf in "$tree"/crates/pdf-syntax/tests/public_key_witnesses/*.pdf; do
            python3 -I -c 'import re, sys
data = open(sys.argv[1], "rb").read()
for found in re.findall(rb"/Recipients \[<([0-9a-f]+)>", data):
    sys.stdout.buffer.write(bytes.fromhex(found.decode()))' "$pdf" > "$root/$t/$(basename "$pdf" .pdf)"
        done
        cp --update=none "$tree"/crates/pdf-pki/tests/envelopes/kari/kari-*.der \
            "$tree"/crates/pdf-pki/tests/envelopes/kari/mqv-*.der \
            "$tree"/crates/pdf-pki/tests/envelopes/kari/openssl-*.der "$root/$t/"
        ;;
    rsa_private_key) cp --update=none "$tree"/crates/pdf-syntax/tests/public_key_witnesses/*.key.der "$root/$t/" ;;
    # RFC 5915's key bare and inside RFC 5958's, on each curve, as this tree's generator wrote them.
    ec_private_key)
        cp --update=none "$tree"/crates/pdf-pki/tests/envelopes/kari/*.ec.der \
            "$tree"/crates/pdf-pki/tests/envelopes/kari/*.p8.der "$root/$t/"
        ;;
    # RFC 3394 section 4.1's and 4.6's vectors, each its KEK followed by its ciphertext.
    key_unwrap)
        python3 -I -c 'import sys
vectors = {
    "rfc3394-4.1": "000102030405060708090A0B0C0D0E0F1FA68B0A8112B447AEF34BD8FB5A7B829D3E862371D2CFE5",
    "rfc3394-4.6": "000102030405060708090A0B0C0D0E0F101112131415161718191A1B1C1D1E1F"
                   "28C9F404C4B810F4CBCCB35CFB87F8263F5786E2D80ED326CBC7F0E71A99F43BFB988B9B7A02DD21",
}
for name, text in vectors.items():
    open(sys.argv[1] + "/" + name, "wb").write(bytes.fromhex(text))' "$root/$t"
        ;;
    # A selector byte (the PDF417 shape, level and compactness) before a field's data: the worked
    # examples the crate's tests pin, ISO/IEC 15438 Table 6 and Annexes C and D, and one of each
    # Data Matrix encodation's sets.
    xfa_barcode)
        python3 -I -c 'import sys
seeds = {
    "table-6": b"\x00PDF417",
    "annex-c": b"\x01" + bytes([231, 101, 11, 97, 205, 2]),
    "annex-d": b"\x02000213298174000",
    "mixed": b"\x07Order 00012345678901234 shipped; ref 98765432109876.",
    "x12": b"\x0bX12*DATA>0123 \r",
    "edifact": b"\x0eEDIFACT:+?^ 0123@",
    "high": b"\x13\x00\x01\xfe\xff binary \x80",
}
for name, data in seeds.items():
    open(sys.argv[1] + "/" + name, "wb").write(data)' "$root/$t"
        ;;
    # BMPs in the shapes XFA templates embed (ADR 8637): XFA 3.3's Example 4.27 (page 147), a
    # 1-bit bitmap with a two-entry table, and a 24-bit one stating `bfOffBits` 0 (ADR 8638).
    xfa_bmp)
        python3 -I -c 'import sys, base64, struct
example = base64.b64decode(
    "Qk1uAQAAAAAAAD4AAAAoAAAAJgAAACYAAAABAAEAAAAAADABAADYDgAA2A4AAAIAAAAAAAAAAAAA"
    "AP///wD//////AAAAP/////8AAAA//////wAAAD//////AAAAP/////8AAAA//////wAAAD8AAAA"
    "/AAAAP38AH78AAAA/fAAHvwAAAD9wAAG/AAAAP2AAAb8AAAA/QAAAvwAAAD9AAAC/AAAAPwAAAD8"
    "AAAA/AAAAPwAAAD8AAAA/AAAAPwAAAD8AAAA/AAAAPwAAAD8AAAA/AAAAPwAAAD8AAAA/AAAAPwA"
    "AAD8AAAA/AAAAPwAAAD8AAAA/AAAAPwAAAD9AAAC/AAAAP0AAAL8AAAA/YAABvwAAAD9wAAG/AAA"
    "AP3gAA78AAAA/fAAHvwAAAD9/AB+/AAAAPwAAAD8AAAA//////wAAAD//////AAAAP/////8AAAA"
    "//////wAAAD//////AAAAP/////8AAAA")
rows = bytes([0, 0, 255, 0, 255, 0, 0, 0]) * 2
packed = b"BM" + struct.pack("<IIIIiiHHIIiiII", 54 + len(rows), 0, 0, 40, 2, 2, 1, 24, 0, 0, 0, 0, 0, 0) + rows
for name, data in {"example-4-27": example, "offset-zero": packed}.items():
    open(sys.argv[1] + "/" + name, "wb").write(data)' "$root/$t"
        ;;
    # TIFFs in the shapes XFA templates embed (ADR 8813): an uncompressed 8-bit greyscale strip, and
    # an LZW one whose rows are horizontal differences (`Predictor` 2), as `xfa_bug1718670_1` holds.
    xfa_tiff)
        python3 -I -c 'import sys, struct
def tiff(fields, strip):
    count = len(fields) + 2
    at = 8 + 2 + count * 12 + 4
    fields = sorted(fields + [(273, 4, at), (279, 4, len(strip))])
    out = b"II" + struct.pack("<HIH", 42, 8, count)
    for tag, kind, value in fields:
        out += struct.pack("<HHI", tag, kind, 1) + (struct.pack("<HH", value, 0) if kind == 3 else struct.pack("<I", value))
    return out + struct.pack("<I", 0) + strip
def msb(codes, width):
    bits = "".join(format(code, "0%db" % width) for code in codes)
    bits += "0" * (-len(bits) % 8)
    return bytes(int(bits[i:i + 8], 2) for i in range(0, len(bits), 8))
grey = [(256, 3, 3), (257, 3, 1), (258, 3, 8), (262, 3, 1)]
seeds = {
    "uncompressed": tiff(grey, bytes([10, 30, 60])),
    "lzw-differenced": tiff(grey + [(259, 3, 5), (317, 3, 2)], msb([256, 10, 20, 30, 257], 9)),
}
for name, data in seeds.items():
    open(sys.argv[1] + "/" + name, "wb").write(data)' "$root/$t"
        ;;
    # GIFs in the shapes XFA templates embed (ADR 8814): one image through a global table, and the
    # same behind a graphic control extension that makes an index transparent.
    xfa_gif)
        python3 -I -c 'import sys
screen = b"GIF89a" + bytes([2, 0, 1, 0, 0x80, 0, 0, 255, 0, 0, 0, 255, 0])
image = bytes([0x2C, 0, 0, 0, 0, 2, 0, 1, 0, 0, 2, 2, 0x44, 0x0A, 0])
control = bytes([0x21, 0xF9, 4, 1, 0, 0, 1, 0])
seeds = {"one-image": screen + image + b"\x3b", "transparent": screen + control + image + b"\x3b"}
for name, data in seeds.items():
    open(sys.argv[1] + "/" + name, "wb").write(data)' "$root/$t"
        ;;
    # XPS packages in the vocabulary `print_job::xps::write` writes (ADR 4447), so the fuzzer starts
    # inside the page markup: a fill, a clip chain around a stroke, a group under an alpha mask
    # drawing a shared geometry, and a glyph run over a rebuilt font.
    xps_read)
        python3 -I -c 'import io, sys, zipfile
NS = "http://schemas.openxps.org/oxps/v1.0"
def package(body, resources=""):
    page = ("<FixedPage xmlns=\"%s\" xmlns:x=\"%s/resourcedictionary-key\" xml:lang=\"und\" Width=\"400\" Height=\"200\">%s"
            "<Canvas RenderTransform=\"1.3333333333333333,0,0,-1.3333333333333333,0,200\">"
            "<Canvas.Clip><PathGeometry Figures=\"M0,0 L300,0 L300,150 L0,150 Z\"/></Canvas.Clip>%s</Canvas></FixedPage>") % (NS, NS, resources, body)
    rels = "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">%s</Relationships>"
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("_rels/.rels", rels % ("<Relationship Id=\"R0\" Type=\"%s/fixedrepresentation\" Target=\"/FixedDocumentSequence.fdseq\"/>" % NS))
        z.writestr("FixedDocumentSequence.fdseq", "<FixedDocumentSequence xmlns=\"%s\"><DocumentReference Source=\"/Documents/1/FixedDocument.fdoc\"/></FixedDocumentSequence>" % NS)
        z.writestr("Documents/1/FixedDocument.fdoc", "<FixedDocument xmlns=\"%s\"><PageContent Source=\"/Documents/1/Pages/1.fpage\" Width=\"400\" Height=\"200\"/></FixedDocument>" % NS)
        z.writestr("Documents/1/Pages/1.fpage", page)
    return out.getvalue()
seeds = {
    "fill": package("<Path Data=\"F1 M10,10 L100,10 C120,40 120,80 100,100 Z\" Fill=\"#FF336699\" Opacity=\"0.5\"/>"),
    "clipped-stroke": package("<Canvas><Canvas.Clip><PathGeometry FillRule=\"EvenOdd\" Transform=\"1,0,0,1,5,5\" Figures=\"M0,0 L80,0 L80,80 Z\"/></Canvas.Clip>"
        "<Path Data=\"M0,0 L50,60 L90,10\" Stroke=\"#FF000000\" StrokeThickness=\"2\" StrokeStartLineCap=\"Round\" StrokeEndLineCap=\"Round\" StrokeDashCap=\"Round\" StrokeLineJoin=\"Miter\" StrokeMiterLimit=\"10\" StrokeDashArray=\"3 1.5\" StrokeDashOffset=\"0.5\"/></Canvas>"),
    "masked-group": package("<Canvas Opacity=\"0.7\"><Canvas.OpacityMask><VisualBrush Viewbox=\"0,0,300,150\" ViewboxUnits=\"Absolute\" Viewport=\"0,0,300,150\" ViewportUnits=\"Absolute\" TileMode=\"None\"><VisualBrush.Visual><Canvas>"
        "<Path Data=\"{StaticResource P0}\" Fill=\"#FF000000\"/></Canvas></VisualBrush.Visual></VisualBrush></Canvas.OpacityMask>"
        "<Path Data=\"{StaticResource P0}\" Fill=\"#FFFF0000\" RenderTransform=\"0.5,0,0,0.5,40,20\"/></Canvas>",
        "<FixedPage.Resources><ResourceDictionary><PathGeometry x:Key=\"P0\" FillRule=\"NonZero\" Figures=\"M0,0 L60,0 L60,60 L0,60 Z\"/></ResourceDictionary></FixedPage.Resources>"),
}
for name, data in seeds.items():
    open(sys.argv[1] + "/" + name, "wb").write(data)' "$root/$t"
        # A glyph run over an obfuscated font the writer rebuilt (ADR 4422), and a JPEG part the
        # writer passed through (ADR 4493), which only the writer can make: each seed is its own
        # package.
        (cd "$tree" && cargo build -q -p print-job --example xps_seeds)
        "$(built)/debug/examples/xps_seeds" "$root/$t" > /dev/null
        ;;
    # XDP documents shaped like XFA 3.3's own merge examples: repeated subforms with data, an
    # empty merge's `initial`, explicit and global references, and a choice set.
    xfa_merge)
        python3 -I -c 'import sys
T = "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"><template>%s</template>%s</xdp:xdp>"
D = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data>%s</xfa:data></xfa:datasets>"
seeds = {
    "members": T % ("<subform name=\"Members\"><field name=\"Date\"/><subform name=\"Member\"><occur min=\"1\" max=\"20\"/><field name=\"First\"/></subform></subform>",
                    D % "<Members><Date>d</Date><Member><First>a</First></Member><Member><First>b</First></Member></Members>"),
    "initial": T % ("<subform name=\"j\"><subform name=\"s\"><occur initial=\"2\"/><subform name=\"e\"><occur initial=\"3\"/><field name=\"n\"/></subform></subform></subform>", ""),
    "refs": T % ("<subform name=\"r\"><subform name=\"s\"><occur min=\"0\" max=\"-1\"/><bind match=\"dataRef\" ref=\"$.s[*]\"/><field name=\"l\"/></subform><field name=\"g\"><bind match=\"global\"/></field></subform>",
                 D % "<r><s><l>1</l></s><s><l>2</l></s></r><g>x</g>"),
    "choice": T % ("<subform name=\"p\"><subformSet relation=\"choice\"><subform name=\"a\"/><subform name=\"b\"/></subformSet><exclGroup name=\"x\"><field name=\"m\"/></exclGroup></subform>",
                   D % "<p><b><c>1</c></b><x>M</x></p>"),
}
for name, text in seeds.items():
    open(sys.argv[1] + "/" + name, "w").write(text)' "$root/$t"
        ;;
    # XDP documents shaped like `xfa-form`'s own layout tests (`crates/xfa-form/src/layout/tests.rs`),
    # each a rule of XFA 3.3's positioned layout: margins, anchors, growth between a minimum and a
    # maximum, presence, a page area's background, a field bound to data, and a subform set.
    xfa_layout)
        python3 -I -c 'import sys
P = "<pageSet><pageArea name=\"X\"><medium short=\"8.5in\" long=\"11in\"/><contentArea name=\"Y\" w=\"8in\" h=\"10in\"/></pageArea></pageSet>"
T = "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"><template><subform name=\"A\">" + P + "%s</subform></template>%s</xdp:xdp>"
D = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data>%s</xfa:data></xfa:datasets>"
seeds = {
    "margins": T % ("<subform name=\"S\" x=\"1in\" y=\"1in\" w=\"4in\" h=\"3in\"><margin leftInset=\"1cm\" topInset=\"0.5cm\" rightInset=\"2mm\" bottomInset=\"3pt\"/><draw name=\"D\" w=\"1in\" h=\"1in\"/></subform>", ""),
    "anchors": T % ("<field name=\"R\" x=\"5in\" y=\"5in\" w=\"2in\" h=\"1in\" anchorType=\"bottomRight\"/><field name=\"M\" x=\"5in\" y=\"5in\" w=\"2in\" h=\"1in\" anchorType=\"middleCenter\"/><draw name=\"G\" x=\"5in\" y=\"5in\" anchorType=\"bottomRight\"><value><text>ab</text></value></draw>", ""),
    "growth": T % ("<draw name=\"Capped\" w=\"1in\" maxH=\"12pt\"><font size=\"10pt\"/><value><text>a\nb\nc</text></value></draw><draw name=\"Swapped\" h=\"1in\" minW=\"2in\" maxW=\"1in\"><value><text>a</text></value></draw><draw name=\"Box\" minW=\"1in\" minH=\"0.5in\"><value><rectangle/></value></draw>", ""),
    "presence": T % ("<draw name=\"Hidden\" presence=\"hidden\" w=\"1in\" h=\"1in\"/><draw name=\"Inactive\" presence=\"inactive\" w=\"1in\" h=\"1in\"/><draw name=\"Invisible\" presence=\"invisible\" w=\"1in\" h=\"1in\"/>", ""),
    "bound": T % ("<field name=\"F\" x=\"1in\" y=\"1in\"/><area name=\"G\" x=\"1in\" y=\"1in\"><margin leftInset=\"1in\"/><draw name=\"D\" w=\"1in\" h=\"1in\"/></area><subform name=\"S\" x=\"1in\" y=\"1in\" w=\"4in\" h=\"4in\"><subformSet><subform name=\"T\" x=\"1in\" y=\"0\" w=\"1in\" h=\"1in\"/></subformSet></subform>", D % "<A><F>value\nof two lines</F></A>"),
    "background": "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"><template><subform name=\"A\" layout=\"position\"><pageSet><pageArea name=\"X\"><draw name=\"XBackground\" x=\"1cm\" y=\"20cm\"><value><text>background text</text></value></draw><contentArea x=\"0.25in\" y=\"0.25in\" w=\"8in\" h=\"10.5in\"/><medium short=\"21cm\" long=\"29.7cm\" orientation=\"landscape\"/></pageArea></pageSet><draw name=\"ABoilerplate\" x=\"1cm\" y=\"12cm\"><value><text>boilerplate text</text></value></draw><field name=\"B\" x=\"2cm\" y=\"2cm\"/></subform></template></xdp:xdp>",
    "prototypes": T % ("<proto><font id=\"H\" typeface=\"Helvetica\" size=\"12pt\"/><field id=\"P\" w=\"2in\"><ui><checkButton size=\"14pt\"/></ui><occur max=\"3\"/></field></proto><field name=\"F\" use=\"#P\" x=\"1in\"><font use=\"#H\"/></field><draw name=\"L\" use=\"#L\"/><field name=\"S\" use=\"$template.A.P\"/>", ""),
    "captions": T % ("<field name=\"C\" x=\"2cm\" y=\"2cm\" w=\"15cm\"><para vAlign=\"bottom\" hAlign=\"right\" marginLeft=\"3pt\" spaceAbove=\"2pt\"/><caption placement=\"bottom\" reserve=\"1cm\"><value><text>Name</text></value></caption><value><text>default</text></value></field><field name=\"B\"><ui><button/></ui><caption placement=\"top\"><value><text>Go</text></value></caption></field><draw name=\"N\"><value><integer>12345</integer></value></draw><draw name=\"R\"><value><exData contentType=\"text/html\"><p>x</p></exData></value></draw><field name=\"D\"><ui><dateTimeEdit/></ui><format><picture>date{DD.MM.YYYY}</picture></format></field>", D % "<A><D>2024-01-31</D></A>"),
}
for name, text in seeds.items():
    open(sys.argv[1] + "/" + name, "w").write(text)' "$root/$t"
        ;;
    # §K.2's array form, the packets cut at NUL bytes in `xfa_resource`'s order (template, datasets,
    # config, localeSet), shaped like `xfa-form`'s splice tests (`datasets.rs`): fields, an exclusion
    # group, a global and a `dataRef` binding, a picture to parse a save under, and a config.
    xfa_resource)
        python3 -I -c 'import sys
T = "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\"><subform name=\"order\"><subform name=\"customer\"><field name=\"name\"><ui><textEdit/></ui></field><field name=\"city\"><ui><textEdit/></ui></field></subform><field name=\"total\"><ui><numericEdit/></ui><ui><picture>z,zz9.99</picture></ui><validate nullTest=\"error\"/></field><field name=\"when\"><ui><dateTimeEdit/></ui><format><picture>date{DD.MM.YYYY}</picture></format><value><date/></value></field><field name=\"region\"><ui><textEdit/></ui><bind match=\"global\"/></field><field name=\"code\"><ui><textEdit/></ui><bind match=\"dataRef\" ref=\"$data.codes.code[1]\"/></field><exclGroup name=\"size\"><field><ui><checkButton/></ui><items><text>S</text></items></field><field><ui><checkButton/></ui><items><text>L</text></items></field></exclGroup><field name=\"pick\"><ui><choiceList open=\"multiSelect\"/></ui><items><text>a</text><text>b</text></items></field></subform></template>"
D = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data>\n<order>\n <customer><name>Old &amp; gone</name></customer>\n</order>\n</xfa:data></xfa:datasets>"
C = "<config xmlns=\"http://www.xfa.org/schema/xci/3.0/\"><present><validate>preSubmit prePrint preSave</validate></present><acrobat><common><locale>de_DE</locale></common></acrobat></config>"
L = "<localeSet xmlns=\"http://www.xfa.org/schema/xfa-locale-set/2.7/\"><locale name=\"de_DE\"><numberSymbols><numberSymbol name=\"decimal\">,</numberSymbol><numberSymbol name=\"grouping\">.</numberSymbol></numberSymbols></locale></localeSet>"
seeds = {"two": T + "\0" + D, "config": T + "\0" + D + "\0" + C, "all": T + "\0" + D + "\0" + C + "\0" + L, "empty": T + "\0<xfa:datasets xmlns:xfa=\"x\"/>"}
for name, text in seeds.items():
    open(sys.argv[1] + "/" + name, "w").write(text)' "$root/$t"
        ;;
    # The picture clauses `xfa-form`'s own tests state, each with its canonical value, alone and
    # with a `localeSet` whose patterns the predefined clauses read.
    xfa_picture) python3 -I "$here/seed_xfa_picture.py" "$tree/crates/xfa-form/src/picture.rs" "$root/$t" ;;
    # Annex O's fragments arrive with a request, never in a file, so the seeds are the fragments
    # this tree's own reader and its tests state.
    fragment)
        grep -ohE '"(page|nameddest|zoom|view|viewrect|highlight|comment|search|fdf|ef|structure)=[^"]*"' \
            "$tree/crates/pdf-model/src/fragment.rs" "$tree/crates/viewer-core/tests/fragments.rs" \
            | tr -d '"' | while IFS= read -r fragment; do
                printf '%s' "$fragment" > "$root/$t/$(printf '%s' "$fragment" | sha256sum | cut -c1-64)"
            done
        ;;
    # The two targets whose input is a process: each seeder runs the program that writes it.
    confined_wire)
        (cd "$tree" && cargo build -q --release -p viewer-confined --bins)
        python3 "$here/seed_confined_wire.py" "$(built)/release/pdf-view-worker" "$root/$t" \
            "$tree"/doc/PDF20_AN002-AF.pdf "$tree"/doc/PDF-Declarations.pdf \
            "$tree"/doc/ISO_32000-2_sponsored_EC3.pdf "$tree"/doc/PDF20_AN001-BPC.pdf \
            "$tree"/doc/pdf.js/test/pdfs/issue15716.pdf
        ;;
    display_list)
        (cd "$tree" && cargo build -q --release -p viewer-confined --example list_over_the_wire)
        "$(built)/release/examples/list_over_the_wire" --seeds "$root/$t" \
            "$tree"/doc/pdf.js/test/pdfs/*.pdf > /dev/null
        ;;
    *)
        echo "seeds.sh: $t has no recipe here, which tests/fuzz_workspace.rs exists to refuse" >&2
        return 1
        ;;
    esac
    counted "$t"
}

# How far the fresh seeds may lead the disk corpus before it is called stale, as a share of the
# fresh figure. A disk corpus that has been fuzzed holds what its campaigns found and is expected to
# lead; it trails only when it is missing what the seeders now produce. Three `-runs=0` passes over
# one corpus print one figure for a single-threaded target, but a target whose code iterates a
# randomly seeded `HashMap` or splits work over threads can move a handful of edges between passes,
# so two per cent of the figure is noise and is not called stale. The gaps trap 107 is about were
# 4.6 and 9 times, so the margin cannot hide one. ADR 1559.
STALE_MARGIN_PERCENT=2

# The limits `doc/verify.md`'s line gives this target, without its run length or fork count: a
# `-runs=0` pass under a different memory limit or input length would report a corpus the campaign
# never loads, and a fork-mode parent prints no `INITED` at all.
limits() {
    grep -E "cargo \+nightly fuzz run +$1( |\$)" "$tree/doc/verify.md" | head -1 | sed -e 's/#.*$//' \
        | grep -oE -- '-(rss_limit_mb|timeout|max_len|malloc_limit_mb)=[0-9]+' | tr '\n' ' ' || true
}

# libFuzzer's `INITED cov` over the corpus `$2` of target `$1`, or a word saying why there is none.
# The pass is told to keep what it finds in `$3`, an empty scratch directory, so `$2` is only read;
# a seed that crashes the target ends the pass before `INITED`, its input goes to `$3`'s artefacts
# rather than to `fuzz/artifacts`, and the word is `crashed`.
inited() {
    local t=$1 corpus=$2 out=$3 log
    if [ ! -d "$corpus" ] || [ -z "$(find -L "$corpus" -maxdepth 1 -type f -print -quit)" ]; then
        echo absent
        return
    fi
    mkdir -p "$out/kept" "$out/artefacts"
    log="$out/libfuzzer.log"
    # Built by `cargo fuzz build` and run by path rather than by `cargo fuzz run`, which creates
    # `fuzz/artifacts/<target>` — a directory in the main checkout — whatever prefix it is given.
    # Without the sanitiser, as a campaign is (`doc/verify.md`): AddressSanitizer's shadow map is
    # what `tools/bounded.sh`'s `RLIMIT_DATA` refuses, and the figure compared is the one the
    # campaign that loads the corpus will see (ADR 1571).
    (cd "$here" && PATH="$HOME/.cargo/bin:$PATH" cargo +nightly fuzz build -O -s none "$t") > "$log" 2>&1 || true
    # shellcheck disable=SC2046 # the limits are separate words by design
    "$(built)/$(rustc -vV | sed -n 's/^host: //p')/release/$t" -runs=0 $(limits "$t") \
        -artifact_prefix="$out/artefacts/" "$out/kept" "$corpus" >> "$log" 2>&1 || true
    if grep -qE 'INITED cov: [0-9]+' "$log"; then
        grep -oE 'INITED cov: [0-9]+' "$log" | head -1 | grep -oE '[0-9]+$'
    elif grep -qE 'out-of-memory|rss limit' "$log"; then
        echo out-of-memory
    elif grep -qE 'ERROR: (libFuzzer|AddressSanitizer)|panicked at|deadly signal' "$log"; then
        echo crashed
    else
        echo failed
    fi
}

# Seeds `$1` afresh into a scratch directory and compares the two corpora's `INITED cov`. The
# scratch directory goes when the comparison is made; only a pass that gave no figure keeps its
# libFuzzer log, which the line naming it points at.
check() {
    local t=$1 scratch disk fresh_cov disk_cov margin missing seeds_disk seeds_fresh
    scratch=$(mktemp -d "${SEEDS_CHECK_DIR:-$(built)}/seeds-check-$t.XXXXXX")
    disk=$here/corpus/$t
    root=$scratch/seeds
    seed "$t" > /dev/null
    seeds_fresh=$(find "$root/$t" -maxdepth 1 -type f | wc -l)
    seeds_disk=$( (find -L "$disk" -maxdepth 1 -type f 2>/dev/null || true) | wc -l)
    disk_cov=$(inited "$t" "$disk" "$scratch/disk")
    fresh_cov=$(inited "$t" "$root/$t" "$scratch/fresh")
    echo "seeds.sh check $t: disk $seeds_disk seeds, INITED cov $disk_cov; fresh $seeds_fresh seeds," \
         "INITED cov $fresh_cov"
    case $fresh_cov in
    *[!0-9]*)
        echo "seeds.sh check $t: not judged — the fresh seeds give no figure ($fresh_cov) under" \
             "doc/verify.md's limits; $scratch/fresh/libfuzzer.log says why"
        rm -rf "$root"
        return
        ;;
    esac
    case $disk_cov in
    *[!0-9]*)
        echo "seeds.sh check $t: STALE — the disk corpus gives no figure ($disk_cov), so a campaign" \
             "on it starts from less than a re-seed would give it"
        ;;
    *)
        margin=$((fresh_cov * STALE_MARGIN_PERCENT / 100))
        if [ $((fresh_cov - disk_cov)) -le "$margin" ]; then
            echo "seeds.sh check $t: current — the disk corpus reaches $disk_cov edges to the fresh" \
                 "seeds' $fresh_cov, inside a margin of $margin"
            rm -rf "$scratch"
            return
        fi
        echo "seeds.sh check $t: STALE — the fresh seeds reach $((fresh_cov - disk_cov)) edges more" \
             "than the disk corpus, past a margin of $margin"
        ;;
    esac
    # What a re-seed would do. The seeders only add, so it is the fresh seeds whose bytes the disk
    # corpus does not already hold, written where the corpus link resolves.
    missing=$(comm -13 \
        <( (find -L "$disk" -maxdepth 1 -type f -exec sha1sum {} + 2>/dev/null || true) | cut -c1-40 | sort -u) \
        <(find "$root/$t" -maxdepth 1 -type f -exec sha1sum {} + | cut -c1-40 | sort -u) | wc -l)
    echo "seeds.sh check $t: a re-seed, \`fuzz/seeds.sh fuzz/corpus $t\` behind the lock, would add" \
         "$missing of the $seeds_fresh fresh seeds to $(readlink -f "$here/corpus")/$t and remove nothing"
    rm -rf "$scratch"
}

if [ $# -gt 0 ]; then chosen=$*; else chosen=$(targets); fi
if [ "$mode" = check ]; then
    for t in $chosen; do check "$t"; done
    exit 0
fi

for t in $chosen; do seed "$t"; done
