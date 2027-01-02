#!/usr/bin/env python3
"""Seed `fuzz/corpus/confined_wire/` with what a real confined worker writes.

    cargo build --release -p viewer-confined --bins
    python3 fuzz/seed_confined_wire.py \
        target/pdf-view-worker fuzz/corpus/confined_wire doc/*.pdf
    python3 fuzz/seed_confined_wire.py --messages

The second form starts no worker: it prints every question as it goes down the wire, a name and its
bytes in hexadecimal, and a test of `viewer-confined` decodes each at every run. So a question without
an entry here, or one whose bytes moved, is red with the change that made it so (ADR 11200).

**Why a script and not a Rust helper.** `fuzz/corpus` is gitignored by policy — the corpora are
large and machine-generated — so a seeded target needs a *recipe* rather than a checked-in
directory, and the `sfnt` and `xmp` targets each have one written down. This is that recipe for
`confined_wire`, and it is a program rather than a paragraph because the transport has a question
per panel and then some.

**And speaking the wire format by hand is half its value.** Everything below — the 18-byte
greeting, the one-byte kind and eight-byte big-endian length of a frame, the payload each command
and each question carries after its discriminant — is a second implementation of
`viewer_confined::protocol`, written from the format rather than from the Rust. Two
implementations agreeing is a check the round-trip tests cannot perform on themselves. See
ADR 0223.

**The discriminants themselves are read out of the Rust, and the coverage is checked**, which is
the eight-hundred-and-sixteenth session's change and the same rule `MAGIC` below is under: a
number is a fact that can be counted, so it is not written down here. This list used to carry the
numbers 1 to 25 by hand and it went **seven** questions stale — `Offset` and `FieldSelection` (ADR
0225), `Fields` (0235), `FreeTextAt` (0238), `Highlight` (0357), `Readback` (0422) and `View`
(0737) all arrived after it was written, and the corpus for this target therefore stated nothing
about any of their answers. The four-hundred-and-forty-fifth session found four of them by hand and
`doc/verify.md` still said four. So the shape of each payload stays hand-written, because that is
the second implementation, and the *population* is now derived: a discriminant `query_kind` states
and this file does not name stops the script rather than being seeded past.

What it keeps is every *payload* the worker sends back — events, answers and any refusal — plus
the command and query payloads it sent, named by their SHA-1 so a re-run adds only what is new.
The document bytes are the one exception: a `Command::Open` payload is the whole file and the
corpus would be the corpus.

Run it at a small viewport (below) so that `Query::Frame`'s answer is a few kilobytes of pixels
rather than four megabytes; the raster path is a length check either way and libFuzzer is faster on
small seeds.
"""
import hashlib
import os
import pathlib
import re
import struct
import subprocess
import sys
import time

ONLY_THE_MESSAGES = sys.argv[1:] == ["--messages"]
if not ONLY_THE_MESSAGES and len(sys.argv) < 4:
    raise SystemExit("usage: seed_confined_wire.py <worker> <directory> <document>… | --messages")
WORKER, OUT, DOCS = (None, None, []) if ONLY_THE_MESSAGES else (sys.argv[1], sys.argv[2], sys.argv[3:])

PROTOCOL = pathlib.Path(__file__).resolve().parent.parent / "crates/viewer-confined/src/protocol.rs"
# The message kinds are stated in the modules under it, one codec per concern (ADR 2256).
SOURCE = "\n".join(
    path.read_text() for path in [PROTOCOL, *sorted(PROTOCOL.with_suffix("").glob("*.rs"))]
)


# The greeting's magic, **read out of the Rust rather than written down here.**
#
# It was written down, as `PDFVCF02`, and the seven-hundred-and-thirty-sixth session found it one
# behind: `MAGIC` had moved to `PDFVCF03` when the panel answers landed and nothing said so, so
# this seeder had been refusing to run — and `confined_wire`'s corpus had been empty — for however
# long. A pinned constant is right (a format change must stop this script, not be seeded past) and
# a *copy* of one is not, which is `CLAUDE.md`'s rule about a fact that can be counted.
def magic():
    found = re.search(r'const MAGIC: &\[u8; 8\] = b"(\w{8})"', SOURCE)
    if not found:
        raise SystemExit(f"{PROTOCOL} states no MAGIC this script can read")
    return found.group(1).encode()


# Every discriminant one of the protocol's two `mod *_kind` blocks states, by its own name.
#
# Read rather than copied, for `magic`'s reason and with a sharper consequence: a *number* that
# goes stale here seeds the wrong question, and a *name* that goes missing is caught below.
def kinds(module):
    block = re.search(rf"mod {module} \{{(.*?)\n\}}", SOURCE, re.S)
    if not block:
        raise SystemExit(f"{PROTOCOL} states no `mod {module}` this script can read")
    return {name: int(value) for name, value in re.findall(r"const (\w+): u8 = (\d+);", block.group(1))}


MAGIC = magic()
QUERY_KIND = kinds("query_kind")
COMMAND_KIND = kinds("command_kind")
METHOD_KIND = kinds("method_kind")


# The greeting's length, read for `magic`'s reason: a build stamp was put into the greeting, a length
# written here stayed eight bytes behind, and the first answer was read out of the stamp's place.
def greeting_length():
    greeting = PROTOCOL.parents[2] / "confined-transport/src/greeting.rs"
    found = re.search(r"pub const LEN: usize = ([\d +]+);", greeting.read_text())
    if not found:
        raise SystemExit(f"{greeting} states no LEN this script can read")
    return sum(int(part) for part in found.group(1).split("+"))


HANDSHAKE = greeting_length()
# The frame layer stays written down, because it is a few kinds that do not grow — a command and the two
# sorts of question out, events, an answer and a refusal back — and it is the half of the second
# implementation that is worth having by hand.
FRAME_COMMAND, FRAME_QUERY, FRAME_REFUSAL, FRAME_METHOD = 1, 2, 5, 20
# What the transport itself carries the other way: a font a page names and does not embed is asked of
# the host, which may offer nothing, and a figure of how far the reading is wants no answer.
RESOURCE_REQUEST, RESOURCE_ANSWER, NOTICE = 0xF0, 0xF1, 0xF2

def u8(v): return bytes([v])
def u32(v): return struct.pack(">I", v)
def u64(v): return struct.pack(">Q", v)
def f32(v): return struct.pack(">f", v)
def blob(b): return u64(len(b)) + b
def text(s): return blob(s.encode())
def frame(kind, payload): return u8(kind) + u64(len(payload)) + payload
# A machine-word count crosses as a fixed 64 bits, and a point as two `f32`s written as their bits.
def usize(v): return u64(v)
def point(x, y): return f32(x) + f32(y)
def an_object(number, generation): return u32(number) + u32(generation)
# `Zoom::Scale`, which is discriminant 3 of the six a magnification can be.
def scale(v): return u8(3) + f32(v)
# `Viewing`: where the reader is looking, as `Command::View` states it and `Answer::View` returns it,
# with no page layout stated.
def viewing(page, magnification, scroll):
    return usize(page) + u8(0) + u8(0) + scale(magnification) + point(*scroll)

# One entry per `Query` discriminant: the constant `query_kind` names it by, and the bytes that
# follow the discriminant. The *shape* is this script's own reading of the format — that is the
# second implementation ADR 0223 wants — and the discriminant is read out of the Rust, because a
# number written down here is a number that goes stale without saying so, which is what happened.
QUERIES = {
    "PAGE_COUNT": b"",
    "CURRENT_PAGE": b"",
    "VIEW": b"",
    "PAGE_GEOMETRY": usize(0),
    "PAGE_LABEL": usize(0),
    "LINK_AT": point(100.0, 100.0),
    "FIELD_AT": point(100.0, 100.0),
    "CARET": point(100.0, 100.0) + usize(0),
    "OFFSET": point(100.0, 100.0) + point(20.0, 30.0),
    "FIELD_SELECTION": point(100.0, 100.0) + usize(0) + usize(3),
    "FREE_TEXT_AT": point(100.0, 100.0),
    "DIRTY": b"",
    "FIND": text("the"),
    "SELECTION": b"",
    "LOGICAL_SELECTION": b"",
    "FOCUS": b"",
    "HIGHLIGHT": b"",
    # A host that holds no frame answer yet, and no page turned away from.
    "FRAME": u64(0) + u8(0),
    "REPORTS": b"",
    "READBACK": b"",
    "OUTLINE": b"",
    "LAYERS": b"",
    "ATTACHMENTS": b"",
    "COLLECTION": b"",
    "ARTICLES": b"",
    "THUMBNAIL": usize(0),
    "PROPERTIES": b"",
    "TITLE_ON_THE_PAGE": b"",
    "HIDDEN_ANNOTATIONS": b"",
    "OPENING": b"",
    "PREFERENCES": b"",
    "POPUPS": b"",
    "FIELDS": b"",
    "ACCESSIBILITY_TREE": b"",
    "PRINT_PAGE": usize(0),
    "MEASURE": usize(3) + point(100.0, 100.0) + point(200.0, 100.0) + point(200.0, 200.0),
    "ATTACHMENT_PREVIEW": text("attachment"),
    "TIMER_DUE": b"",
    "EXTERNAL_FILES": b"",
    "TEXT": b"",
    "TEXT_AT": point(100.0, 100.0),
    "PRINT_SIZE": usize(0),
    "TRUSTED_LIST_REFERENCES": b"",
    "SCREEN": an_object(1, 0),
    "SIGNATURES": b"",
    "REVOCATION_LOCATIONS": b"",
    "SAVE_READS_TYPING_LANGUAGE": b"",
    "ANNOTATION_AT": point(100.0, 100.0),
    "ANNOTATION_OBJECT": an_object(1, 0),
}

# The same of what a viewer answers by a method: what follows the name of the answer that is held, which
# is none here, and the discriminant.
METHODS = {
    "STANDING": u64(1),
    "ABOUT": u64(1),
    "PAST": u64(1),
    "EARLIER_STATES": u64(1),
    "SHOWN_AT": u8(1) + usize(0),
    "SIGNATURE_MARKS": b"",
    "REFUSES": u8(0) + u8(0),
    "UNDER": u8(0) + point(10.0, 10.0),
    "NOTE_SAYS": an_object(1, 0),
    "MATCH_AS": u8(0) + u8(1),
    "WORDS": usize(0),
    "PLACES": usize(0) + text("a") + u8(0) + u8(0),
    "COMMENTS": usize(0),
    "PICTURE": u8(1) + u64(1),
    "PAGE_NAMES": u64(1),
}
# What is read on a thread beside the worker's is answered with this byte until it is there.
ANSWERED_LATER = b"\x02"

# The check that makes the paragraph above true rather than hopeful. A question the transport
# carries and this script does not ask is a question whose *answer* has never been seeded, and the
# answers are most of what this target decodes — so it stops here rather than seeding 31 of 32 and
# reporting success.
def covered(module, stated, asked):
    unasked = sorted(stated.keys() - asked.keys(), key=lambda name: stated[name])
    if unasked:
        raise SystemExit(
            f"{PROTOCOL}'s `{module}` states {len(stated)} questions and this script asks "
            f"{len(asked)}. Unasked: {', '.join(unasked)}.\n"
            "Add one entry per name above, stating the bytes that follow the discriminant, and "
            "re-seed. A question nobody asks is an answer nobody has fuzzed."
        )
    gone = sorted(asked.keys() - stated.keys())
    if gone:
        raise SystemExit(
            f"this script asks for {', '.join(gone)}, which `{PROTOCOL}`'s `{module}` no longer "
            "states. The format moved; read it and follow."
        )


covered("query_kind", QUERY_KIND, QUERIES)
covered("method_kind", METHOD_KIND, METHODS)

# Every question in the order of its number, as it goes down the wire.
ASKED = [
    (name, u8(QUERY_KIND[name]) + QUERIES[name])
    for name in sorted(QUERIES, key=lambda name: QUERY_KIND[name])
]
ASKED_BY_METHOD = [
    (name, u64(0) + u8(METHOD_KIND[name]) + METHODS[name])
    for name in sorted(METHODS, key=lambda name: METHOD_KIND[name])
]

# The commands sent before the questions, by the name `command_kind` has for each. Small, for the
# viewport's reason above.
def resize(): return u8(COMMAND_KIND["RESIZE"]) + u32(48) + u32(64) + f32(1.0)
# The document's number, that its bytes follow, and neither a password nor a fragment.
def opening(document): return u8(COMMAND_KIND["OPEN"]) + u64(1) + u8(0) + blob(document) + u8(0) + u8(0)
def looking(): return u8(COMMAND_KIND["VIEW"]) + viewing(0, 1.25, (0.0, 40.0))

if ONLY_THE_MESSAGES:
    for name, payload in ASKED:
        print("question", name, payload.hex())
    for name, payload in ASKED_BY_METHOD:
        print("method", name, payload.hex())
    for name, payload in [("RESIZE", resize()), ("OPEN", opening(b"%PDF")), ("VIEW", looking())]:
        print("command", name, payload.hex())
    raise SystemExit(0)

os.makedirs(OUT, exist_ok=True)
written = 0

def keep(payload):
    global written
    if not payload:
        return
    name = hashlib.sha1(payload).hexdigest()
    path = os.path.join(OUT, name)
    if not os.path.exists(path):
        with open(path, "wb") as handle:
            handle.write(payload)
        written += 1

def read_frame(pipe):
    header = pipe.read(9)
    if len(header) < 9:
        raise SystemExit("the worker closed its output")
    kind = header[0]
    length = struct.unpack(">Q", header[1:])[0]
    payload = pipe.read(length) if length else b""
    return kind, payload

def exchange(worker, document, name, kind, payload, seed_the_payload=True):
    """Send one frame, keep what it is worth keeping, and say so when the worker refuses.

    The payload sent is a seed too, and not only the answer: `wire::command` and `wire::query` are
    two of the four decoders this target runs over every input, so a valid command is worth as much
    to them as a valid answer is to `wire::answer`. `Command::Open`'s is the exception — it is the
    document, and a corpus of documents is a different target's.
    """
    worker.stdin.write(frame(kind, payload))
    worker.stdin.flush()
    if seed_the_payload:
        keep(payload)
    reply, answer = read_frame(worker.stdout)
    while reply in (RESOURCE_REQUEST, NOTICE):
        if reply == RESOURCE_REQUEST:
            worker.stdin.write(frame(RESOURCE_ANSWER, b""))
            worker.stdin.flush()
        reply, answer = read_frame(worker.stdout)
    if reply == FRAME_REFUSAL:
        # What no worker reads seeds nothing of its answer, which is what this is for.
        raise SystemExit(f"{document} {name}: refused — {answer.decode(errors='replace')}")
    keep(answer)
    return answer


for document in DOCS:
    with open(document, "rb") as handle:
        bytes_of = handle.read()
    worker = subprocess.Popen([WORKER], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    greeting = worker.stdout.read(HANDSHAKE)
    assert greeting[:8] == MAGIC, (greeting[:8], MAGIC)

    exchange(worker, document, "resize",
             FRAME_COMMAND, resize())
    exchange(worker, document, "open",
             FRAME_COMMAND, opening(bytes_of),
             seed_the_payload=False)
    # Before the questions rather than after them, so that `Query::View`'s answer is a place the
    # reader was put rather than the one a worker starts at.
    exchange(worker, document, "view",
             FRAME_COMMAND, looking())

    for name, payload in ASKED:
        exchange(worker, document, name.lower(), FRAME_QUERY, payload)
    # The first frame answer is held now, so the next names what it carried.
    exchange(worker, document, "frame again",
             FRAME_QUERY, u8(QUERY_KIND["FRAME"]) + u64(1) + u8(1))

    for name, payload in ASKED_BY_METHOD:
        while exchange(worker, document, name.lower(), FRAME_METHOD, payload) == ANSWERED_LATER:
            time.sleep(0.01)

    worker.stdin.close()
    worker.wait()
    print(f"{document}: done")

print(f"{written} seed(s) written to {OUT}")
