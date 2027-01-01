# How a signature is verified

Status: **standing** — a walk, not a reference. Read by: a student, or a new contributor, who has
followed [how a page lands on the screen](how-a-page-lands-on-the-screen.md) and now wants to follow
what the program does with a document somebody *signed*: the field that holds the signature, the
bytes it names and the digest recomputed over them, the CMS container and the key it is checked
under, the certification path and what the file says about revocation, the signer's policy, and
the sentences a reader is finally shown. `doc/crate-map.md` says what each crate is responsible
for; this says what happens **in order**.

**It describes the signature stack of `pdf-signature` and of `viewer-core`'s
`crates/viewer-core/src/notes.rs`**, whose `note:` lines are the sentences the window prints. The
policy rules of all three syntaxes ETSI defines — TR 102 272's ASN.1, TS 119 172-3's ASN.1 and TS
119 172-2's XML — are read and enforced by `crates/pdf-signature/src/policy_rules.rs` (ADRs 2560,
2580, 2604, 2644 and 2710); stage 4 says what stays unenforced (see
[Keeping this document true](#keeping-this-document-true)).

**This document is checked and it is also allowed to be wrong, and those two facts are the reason
for its last section.** `tools/conformance/tests/teaching.rs` holds every path and every
`file::name` pair it writes to a file that exists and a name the file contains, and every ADR it
cites to a record. It cannot hold a *sentence* true: when a round moves a stage, the sentence about
the stage is the round's to redraw. Each diagram below ends with a **Maintenance note** that says
which files and records it depends on, so the round that changes one knows which diagram it has
made stale.

**One rule about quotation runs through all of it.** ETSI's texts — EN 319 122-1, EN 319 102-1,
TR 102 272 and the TS 119 172 parts — permit no reproduction, so nothing in this tree quotes them:
they are cited by clause and paraphrased (ADR 1085). ISO 32000-2 is quoted the usual way, with a
`§`, and so are the RFCs, which are free to quote.

**And one word runs through all of it: *valid*.** Every stage below answers a question and says
less than that word. A digest that matches, a signature that verifies, a path that reaches an
anchor — each is a fact, and only the last stage may join them into the word, through a type that
cannot be made any other way. Watching where the word is *not* said is most of what this walk
teaches.

## The running example

`bug854315.pdf`, a one-page document from pdf.js's test corpus (a submodule this tree links rather than holds,
so it is named here by its file name alone) and the witness `crates/viewer-core/src/notes.rs` names for one branch of stage 2. It
has one signature field whose value is an `adbe.pkcs7.detached` signature — the most common
`/SubFilter` there is — and its `SignerInfo` carries **no signed attributes**. That one fact
decides more of the walk than anything else in the file, which is why it is the example.

The request is the window opening the file, and nothing else:

```text
quorra bug854315.pdf
```

No trust anchors are named (no `--trust-anchors`), which is every host's default. What the window
prints on its terminal, once the first page is on the screen, is read off a `dev` build of `quorra`
under Xvfb — one sentence a line:

```text
note: this document is signed by Paul Frey (Qualified Signature) (the name in the signer's certificate, which the file carries), reason: Scopo della firma: Genehmigt, at 2011-01-17T23:52:39+01:00 as the file states it
note: and that signature verifies under the 2048-bit RSA (PKCS #1 v1.5) key in a certificate the file itself carries, directly over the signed part of the file — so those bytes are the ones that were signed and none of them has changed since
note: that signature carries a timestamp of its own, of 20110117225318.526Z, made for this signature (ISO 32000-2 §12.8.3.3.1's unsigned signature timestamp attribute, RFC 3161 Appendix A: the genTime it states, and the imprint inside it is the digest of this signature's own bytes). Whether the authority that issued it is one to believe is the same unanswered question as above
note: of the three questions a signature asks, this program answers two: whether the bytes it covers changed since it was signed (§12.8.1's digest, recomputed above) and whether the signature verifies under the public key in the certificate the file itself carries (§12.8.3.3.1). It does not answer the third — it has no certificate store and makes no network request, so it does not know whether that certificate belongs to anyone you have reason to believe. It says whether a certificate was revoked only from the material the file itself carries, and only once somebody names a certification authority to end the chain at, which nobody has done for this reading. A signature that verifies here was made by whoever holds the key in a certificate that arrived with the document, which is not the same as a valid signature. Nothing here says valid
```

Four lines. The first and the last are stage 5's wording; the second is stage 2's answer, which here
settles stage 1's too; the third is the signature's own RFC 3161 timestamp, read and checked against
the signature's bytes, whose authority nobody has vouched for — stage 3's question, unasked. No line
says what the range leaves out (it leaves out nothing), no line is a verdict (no anchor was named),
and no line is about a policy (the signature states none).

## The whole walk

Five stages. The first two answer the two questions a file can answer about itself: *have the
bytes it covers changed since it was signed* (stage 1, the byte range and its digest) and *does the
signature verify under the key in the certificate the file carries* (stage 2, the CMS container).
The third answers the question a file cannot answer about itself — *is that key anybody's* — and
only when a host has said whom to believe (stage 3, the certification path and the document's own
revocation material). The fourth reads what the signer committed to beyond the bytes (stage 4, the
signature policy). The fifth joins the answers into a verdict and words every answer for a person
(stage 5). In a window all five run on a thread beside the document, and until they are done the
window says that the signatures are not checked yet (ADR 10232). Then one line above the page says the
worst of them in a sentence for anybody, a strip beside the page names each signer at the place of the signature (ADR 11427), and *Notices*
holds every sentence of stage 5 (ADR 11213).

The first three are §12.8.1's own division. The standard writes them as one paragraph: the
signer's certificate is to be determined and verified, and "[t]he digest shall be recomputed and
compared with the one stored in the document". ADR 0215 is the decision to answer them separately,
because questions 1 and 2 need no trust store and the whole clause used to be refused on question
3's infrastructure.

```mermaid
flowchart TD
    ASK["the window presents its first frame<br/>viewer-host/src/report.rs::Due says the report is due: Command::Report"]
    BESIDE["the signatures are still being checked<br/>the window's thread runs the Preparation<br/>viewer-core/src/open.rs, ADR 10232"]
    ONCE["Open::about: a OnceLock, worded once per trust policy<br/>viewer-core/src/open/deferred.rs<br/>ADR 1044"]
    FIND["stage 1: the field, the range, the digest<br/>pdf-signature/src/signature.rs<br/>ADR 0215, ADR 0812"]
    CMS["stage 2: the CMS container and the signer's key<br/>pdf-pki/src/der.rs, pdf-signature/src/cms.rs, pdf-pki/src/x509.rs<br/>ADR 0229, ADR 0532"]
    PATH["stage 3: the path, revocation, the instant<br/>pdf-signature/src/trust.rs, pdf-signature/src/revocation.rs, pdf-signature/src/timestamp.rs<br/>ADR 1039, ADR 1067, ADR 1071"]
    POLICY["stage 4: the signer's policy<br/>pdf-signature/src/policy.rs, pdf-signature/src/policy_rules.rs<br/>ADR 1219, ADR 2560"]
    VERDICT["stage 5: the verdict and the sentences<br/>pdf-signature/src/verdict.rs, viewer-core/src/notes.rs<br/>ADR 1076"]
    SAID["Event::Reported with no page<br/>each sentence goes to Notices and the terminal, and the worst signature to the line above the page, ADR 11213"]

    ASK --> BESIDE --> ONCE
    ONCE -->|"notes::about, then signatures"| FIND
    FIND -->|"Integrity"| CMS
    CMS -->|"Authenticity"| VERDICT
    CMS -->|"only where a host named an anchor or a trusted list"| PATH
    PATH -->|"Trust, at a BestSignatureTime"| VERDICT
    CMS -->|"a signature-policy-identifier"| POLICY
    POLICY -->|"a broken constraint: Reservation::PolicyConstraintBroken"| VERDICT
    VERDICT --> SAID
```

**Maintenance note.** Depends on: `crates/viewer-host/src/report.rs`,
`crates/viewer-ui/src/bin/quorra/surface.rs`, `crates/viewer-core/src/viewer/navigation.rs`, `crates/viewer-core/src/open/deferred.rs`,
`crates/viewer-core/src/notes.rs`, `crates/pdf-signature/src/signature.rs`,
`crates/pdf-signature/src/verdict.rs`, `crates/viewer-core/src/open.rs`, ADR 0215, ADR 1044 and ADR 10232. Redraw it when the report moves onto
the open path, when a stage is added or two merge, or when the policy's findings stop deciding
the verdict (`Verdict::under_policy` turns a `Valid` into a reservation for a broken constraint). The rule it draws — **only stage 5 may say *valid*, and
only after stage 3 reached an anchor a host supplied** — is ADR 1076's, and it is the one to keep
true above all.

## Stage 1 — the field, the byte range and the digest (`pdf-signature`)

**Question answered:** which signatures does this file hold, what bytes did each one sign, and do
those bytes still hash to what the signature recorded?

1. **The form is walked whatever `/SigFlags` says.** `crates/pdf-signature/src/signature.rs::signatures`
   reads the catalog's `/AcroForm` and descends its `/Fields`. Table 225's bit 1 of `/SigFlags`,
   `SignaturesExist`, says that a signature field exists when it is set; the clause states no
   converse, and §12.8.5.2 determines a document timestamp's existence by examining the signature
   fields. A clear or absent bit therefore says nothing, and a file that under-describes itself still
   has the signatures it holds (ADR 2814). The flag is a hint a host may use to enable signature
   menus and is not a gate here.
2. **The walk is bounded before it starts.** `collect` descends `/Fields` and `/Kids` with a set of
   the objects already seen, a depth limit, `MAX_SIGNATURES`, and `MAX_SIGNATURE_OCTETS` for the
   strings those signatures copy, so a field tree that loops, nests without end or names one long
   string a thousand times costs a bounded amount, and `signature_walk_was_cut` says where a bound left
   fields unwalked. A field whose `/FT` is `/Sig`, its own or the one it inherits from the field
   above (Table 226), and whose `/V` is a dictionary is handed to `crates/pdf-signature/src/signature.rs::read`, which makes Table 255's
   `Signature` — and answers `None` for a dictionary with neither `/ByteRange` nor `/Contents`,
   which is a field prepared for a signature and never signed, and is counted as a place still to sign at
   (`signature.rs::places_not_signed`). The same walk notes the widgets of each signature field, which is how a window
   knows where on a page a signature stands (`signature.rs::signature_widgets`, stage 5). `signature.rs::every_signature`,
   which the report and the comparison of a signed file's versions (ADR 11436) both ask, adds
   the two signatures §12.8.6's `/Perms` names (the `/DocMDP` and `/UR3` ones), which may be
   reachable from nowhere else. A usage rights signature is referenced from `/Perms` alone, so a
   later update that wrote a catalog without it would hide it; `signature.rs::usage_rights_signatures`
   therefore reads `/Perms /UR3` from the current catalog and then from every earlier revision,
   newest first, each signature once (ADR 4063). A signature that only an earlier revision names,
   one an update took out of the form or out of `/Perms`, stays in the report
   (`signature.rs::earlier_signatures`, ADR 10384); revisions the cross-reference chain does not
   come to are looked for where the file shows that it holds one (ADRs 10439, 10466), and each
   revision ends at its `startxref`, with or without an `%%EOF` (ADR 10467).
3. **What the range covers needs no cryptography.** `Signature::coverage` is arithmetic over the
   pairs against the file's length: `Coverage::WholeFile`, `Coverage::Unsigned` with the number of
   bytes after the range — an incremental update appended after signing, which §12.8.1's NOTE 1
   makes the ordinary way a signed document goes on being used — or `Coverage::Malformed`.
   `Signature::must_cover_whole_file` names the dictionaries for which whole-file coverage is a
   `shall` rather than a `should` — Table 255's `ETSI.CAdES.detached` and `ETSI.RFC3161`, and any
   document timestamp — and even for those a tail is a broken `shall` only where
   `Signature::covers_its_revision` says no: §12.8.1 reads "the entire PDF file", once a file holds
   several revisions, as the bytes up to the `%%EOF` that ends the signature's own update, so a
   range that stops at an end-of-file marker covers its revision and the tail is later updates
   (ADR 3230). The marker's five bytes are not enough: `Signature::signed_end` also asks that a
   cross-reference section of the file's chain begin between the signature value and the marker,
   because §7.5.6 has an update end with its section and trailer, and `%%EOF` inside a string of the
   signed update ends nothing (ADR 9038).
   `Signature::excluded` asks the question arithmetic cannot — *what sits in the gap* — because
   §12.8.1 says the only thing left out is the signature value itself, and bytes in the gap that are
   not `/Contents` are the classic forgery.
   `crates/pdf-signature/src/verdict/binding.rs::Binding` measures the range against the file
   (`Binding::of_range`): the gap must hold only the signature value, where
   `Excluded::TheSignatureValue`, `Excluded::TheDigitsOfTheSignatureValue` and `Excluded::Nothing`
   hide nothing, and the range must cover its revision (`Signature::covers_its_revision`). A range that goes
   on behind the last byte is told apart from one that fits no file (`Unbound::EndsPastTheFile`, ADR 11337),
   and a file cut inside its last save, which opens as the save before it, is known by the objects behind
   its last `startxref` (`signature.rs::ends_in_an_unfinished_save`, ADR 11340). Stage 5's
   verdict reads that `Binding`, so a range that hides bytes is never called valid (§12.8.1,
   ADR 3937).
4. **The recorded digest is found by the `/SubFilter`, never by trying.** `Signature::integrity`
   reads the value through `crates/pdf-signature/src/cms.rs::signed_data` (stage 2 says how) and
   takes the digest from the one place the format puts it: a document timestamp's `TSTInfo`
   imprint, `adbe.pkcs7.sha1`'s encapsulated SHA-1, or every other CMS format's `message-digest`
   signed attribute. Guessing from the encoding would compare the wrong two values for
   `adbe.pkcs7.sha1` and report a modified document that is not.
5. **The file is read once, a window at a time.** `Signature::signed_digests` digests every range
   off `pdf_syntax::FileBytes` without holding the signed bytes in memory — on a signed document
   that is nearly the whole file, and none of it draws a page (ADR 0812). One route is the
   exception, and it is stage 2's: an `EdDSA` signature over the document's own bytes, with no
   signed attributes, signs the message itself rather than a digest of it — RFC 8032 hashes
   `R ‖ A ‖ M` inside the verification — so `Signature::signed_bytes` hands
   `crates/pdf-signature/src/eddsa.rs::verify` every range whole.

The answer is `crates/pdf-signature/src/signature.rs::Integrity`, and its variants are the point:
`Changed` and `Unchanged` name the digest; `UnderTheSignersKey` says nothing records the digest in
the open; `NoDigestOfTheDocument` says the value records no digest of the document and its
signature is over something other than the document's bytes; `RangeNotInThisFile`, `RangeNotReadable`, `UnknownDigest`, `NoSignatureValue` and
`Unreadable` each say why the question was not answered rather than answering it wrongly. **A
matching digest proves less than a mismatching one**: the recorded digest sits beside the
signature, so whoever edits the document can edit it too. A difference proves the bytes moved; an
agreement proves only that nothing changed carelessly, until stage 2 shows the digest is under the
signer's key.

In the example, the range covers the whole file, so no tail line is printed; and the `SignerInfo`
has no signed attributes, so there is no `message-digest` to compare and the answer is
`UnderTheSignersKey` — which stage 5 does not print, because stage 2's answer settles it.

```mermaid
flowchart TD
    FORM["/AcroForm: /Fields walked<br/>whatever Table 225's /SigFlags says"]
    WALK["collect: /Fields and /Kids<br/>seen set, depth limit, MAX_SIGNATURES"]
    READ["signature.rs::read: Table 255's Signature<br/>None for a field never signed"]
    PERMS["every_signature: and the /DocMDP and /UR3 signatures of /Perms"]
    COVER["Signature::coverage and Signature::excluded<br/>arithmetic, and what sits in the gap"]
    BIND["Binding::of_range<br/>the gap holds only the value, the range covers its revision"]
    WHICH["Signature::integrity: the recorded digest, chosen by /SubFilter"]
    DIGEST["Signature::signed_digests: the file read once, a window at a time"]
    ANSWER["Integrity: Changed, Unchanged, UnderTheSignersKey, NoDigestOfTheDocument, or why not"]

    FORM --> WALK --> READ --> PERMS --> COVER --> BIND
    PERMS --> WHICH --> DIGEST --> ANSWER
```

**Maintenance note.** Depends on: `crates/pdf-signature/src/signature.rs` (`signatures`,
`collect`, `read`, `coverage`, `excluded`, `must_cover_whole_file`, `covers_its_revision`,
`signed_end`, `integrity`, `signed_digests`, `signed_bytes`, `usage_rights_signatures`, `every_signature`),
`crates/pdf-signature/src/cms.rs` (`signed_data`), `crates/pdf-signature/src/eddsa.rs`,
`crates/pdf-signature/src/verdict/binding.rs` (`Binding`, `of_range`),
`crates/viewer-core/src/notes.rs` (`range_notes`), ADR 0215, ADR 0812, ADR 2814,
ADR 3230, ADR 3937, ADR 4063, ADR 9038, ADR 11337 and ADR 11340.
Redraw it when a new `/SubFilter` places its digest somewhere else, when the walk starts to depend on
`/SigFlags`, or when a route other than `EdDSA`'s starts holding the signed bytes in memory. A test of this stage's
behaviour over real files is `crates/pdf-signature/tests/signatures.rs`.

## Stage 2 — the CMS container and the signer's key (`pdf-signature`)

**Question answered:** what is inside the signature value, which certificate signed it, and does the
signature verify under that certificate's key?

§12.8.3.3.1 says what the value is: "When CMS signatures are used, the value of Contents shall be a
DER-encoded CMS binary data object containing the signature." Reading one is reading a stranger's
ASN.1, so this stage is mostly about bounds.

1. **One ASN.1 reader, in the tree, bounded.** `crates/pdf-pki/src/der.rs` is X.690's
   tag-length-value reader and the tree's only ASN.1; `der.rs::tlv` beside it writes the few values
   this tree makes itself. Reading allocates nothing — every accessor hands
   back a sub-slice of the caller's buffer — and every loop is bounded by something that is not the
   file's own arithmetic: `MAX_DEPTH` for nesting, `MAX_VALUE` for the whole input, four octets for
   a length, one octet for an identifier — X.690 clause 8.1.2.4's high-tag-number form, which no
   structure read here has, is refused by name rather than misframed (ADR 9130). ADR 0215 argues an in-tree reader over a dependency for input this hostile, and ADR
   0229 weighs a general ASN.1 package against it when the certificates had to be read too.
2. **BER where RFC 5652 writes BER, DER where it writes DER.** Producers write indefinite lengths,
   which DER forbids — Adobe's own handler opens its `ContentInfo` with `30 80` — so the reader
   accepts them. But RFC 5652 section 2 names the one region that must be DER, the signed
   attributes, and `crates/pdf-pki/src/der.rs::is_canonical` is what a caller about to digest
   that region asks first. The tolerance has the RFC's boundary, not the reader's.
3. **The container, read for what the questions need.** `crates/pdf-signature/src/cms.rs::signed_data`
   makes a `SignedData` of slices: the encapsulated content and its type, the certificates (at most
   `MAX_CERTIFICATES`, the store's bound per array: a bound on what is read, while the searches that
   check signatures over the list choose by name before their own, ADR 6117), the first `SignerInfo`'s digest and signature algorithms, its signed and
   unsigned attributes, its signature value, and the `message-digest` stage 1 compared. A value
   may hold several `SignerInfo`s: the first is the one read, and the rest are counted
   (`SignedData::signers`). Nothing here is a trust decision.
4. **The verification, in the order the clause states it.** `Signature::authenticity` sends
   §12.8.3.2's `adbe.x509.rsa_sha1` — a PKCS #1 value with the certificate in `/Cert` and no CMS
   object at all — down its own path, and every CMS format to
   `crates/pdf-signature/src/signature.rs::authenticity_of`, which takes these steps and returns at
   the first that does not hold:
   - the signature algorithm is one this program knows, and the signer's certificate is among the
     certificates the value carries, found by RFC 5652's `issuerAndSerialNumber` or
     `subjectKeyIdentifier` (`signer_certificate`);
   - **§12.8.3.4.5 a)'s first sentence before its second**: where the signer signed a hash of the
     certificate it meant (RFC 5035's signing-certificate attribute, read by
     `crates/pdf-signature/src/ess.rs`), `signing_certificate_bindings` compares it — so a
     `Verified` never exists, even for a moment, over a certificate the signer did not name;
   - the certificate is read by `crates/pdf-pki/src/x509.rs::read` for its key, and a key or
     curve this program does not compute is named by its identifier;
   - the signed attributes, if any, are held to DER;
   - **what is signed** is settled by RFC 5652 section 5.4: the signed attributes if there are any,
     the encapsulated content if there is one, and otherwise the document's bytes themselves
     (`Signed`);
   - the pair — the `SignerInfo`'s algorithm and the certificate's key — picks one family:
     RFC 8017's two RSA paddings (`crates/pdf-signature/src/pkcs1.rs::verify`,
     `crates/pdf-signature/src/pss.rs::verify`), DSA (`crates/pdf-signature/src/dsa.rs::verify`),
     ECDSA (`crates/pdf-signature/src/ecdsa.rs::verify`) or `EdDSA`
     (`crates/pdf-signature/src/eddsa.rs::verify`). A pair that contradicts itself — DSA named over
     an RSA key — is refused, because choosing which claim to believe would be this program
     inventing a fact.

The answer is `Authenticity`, and its strongest variant is `Authenticity::Verified`, which means
exactly this: the signature was made with the key in a certificate **that arrived in the same file**.
A forger who edits the document cannot produce that, so it is a real check, but it is not a
statement that the signer is anybody (ADR 0229). The arithmetic is reviewed code behind
`crates/pdf-pki/src/bigint.rs`, a seam that keeps the budgets and the refusal names this
project's own; the two curves no reviewed package carries are this tree's own stopgaps behind the
ECDSA and `EdDSA` modules' named-curve seams: Ed448 is a module private to `pdf-signature`
(`crates/pdf-signature/src/ed448.rs`, ADR 1386), and brainpoolP512r1 is `pdf-pki`'s
`crates/pdf-pki/src/ec/brainpool_p512.rs`, which key agreement shares (ADRs 1385 and 3157).

In the example there are no signed attributes and no encapsulated content, so what was signed is
`Signed::TheDocumentsBytes` — the byte range itself — and, the key being RSA, the digest the
signature commits to is recomputed off the file a window at a time, as in stage 1. The signature verifies. **Here question 1's
answer comes from question 2**, and `notes.rs`'s `verdicts` says so by printing one sentence, not
the two that would call the same question unanswered and then answer it.

```mermaid
flowchart TD
    VALUE["/Contents: a hex string, zero-padded"]
    DER["der.rs: tag, length, value<br/>MAX_DEPTH, MAX_VALUE, one identifier octet; BER accepted"]
    SD["cms.rs::signed_data: SignedData of slices<br/>MAX_CERTIFICATES"]
    RSA1["adbe.x509.rsa_sha1: PKCS #1 under /Cert's first certificate"]
    SIGNER["signer_certificate: issuerAndSerialNumber or subjectKeyIdentifier"]
    ESS["signing_certificate_bindings: §12.8.3.4.5 a), ess.rs"]
    KEY["x509.rs::read: subjectPublicKeyInfo"]
    CANON["der.rs::is_canonical over the signed attributes"]
    OVER["Signed: attributes, encapsulated content, or the document's bytes"]
    FAMILY["pkcs1, pss, dsa, ecdsa, eddsa: the pair picks one"]
    ANSWER["Authenticity: Verified, NotUnderThatKey, or why not"]

    VALUE --> DER --> SD --> SIGNER --> ESS --> KEY --> CANON --> OVER --> FAMILY --> ANSWER
    VALUE -->|"/SubFilter adbe.x509.rsa_sha1"| RSA1 --> ANSWER
```

**Maintenance note.** Depends on: `crates/pdf-pki/src/der.rs`,
`crates/pdf-signature/src/cms.rs`, `crates/pdf-signature/src/ess.rs`,
`crates/pdf-pki/src/x509.rs`, `crates/pdf-signature/src/signature.rs` (`authenticity`,
`authenticity_of`, `signing_certificate_bindings`, `signed_bytes`), the five family modules
`crates/pdf-signature/src/pkcs1.rs`, `crates/pdf-signature/src/pss.rs`,
`crates/pdf-signature/src/dsa.rs`, `crates/pdf-signature/src/ecdsa.rs` and
`crates/pdf-signature/src/eddsa.rs`, `crates/pdf-pki/src/bigint.rs`,
`crates/pdf-signature/src/ed448.rs`, `crates/pdf-pki/src/ec/brainpool_p512.rs`,
`crates/viewer-core/src/notes.rs` (`verdicts`), ADR 0215, ADR 0229, ADR 0532, ADR 1385, ADR 1386,
ADR 3157, ADR 6117 and ADR 9130. Redraw it when the order of `authenticity_of`'s steps changes, when a family or a curve
is added, or when reading with `der.rs` starts allocating.

## Stage 3 — the certification path, revocation and the instant (`pdf-signature`, `viewer-core`)

**Question answered:** is the signer's certificate anybody's the reader was told to believe, had it
been revoked, and as of when is either asked?

§12.8.3.4.5 b) hands the path to RFC 5280 clause 6, "using a set of validation parameters"; RFC
5280 section 6.1.1 makes the trust anchors one of those parameters — input (d) — and section 6.1
says choosing them is a matter of policy (ADR 1039). **That sentence is this stage's design.**

1. **The anchors are an input, and empty by default.** `crates/pdf-signature/src/trust.rs` holds
   no certificate list, reads no file, opens no socket and asks no clock (ADR 1039). A host reads a
   directory of certificates — named by `--trust-anchors`, in the settings or in an organisation's
   file, on Windows its policies (ADRs 11347, 11348, 11537), read by `crates/viewer-host/src/policy.rs::trust_anchors` — and hands `viewer-core` a `TrustPolicy` by
   `Command::Trust`. Beside the anchors a host may hand over ETSI TS 119 612 trusted lists
   (`TrustPolicy::lists`, the window's `--trusted-lists`, ADR 2834), the second source of anchors.
   With neither, `verdicts` in `notes.rs` returns before the path is asked at all —
   `Signature::trust` would answer `Trust::NoAnchorSupplied` — and it returns there for a document
   time stamp whatever was handed over, since that is no signature of the document and its authority
   is asked about in step 4 (ADR 11113). The empty case is the example's, and is why its output has no
   verdict line. With either, `notes.rs`'s `listed_or_local` first asks
   `crates/pdf-signature/src/trusted_list.rs::listed_anchors` for each listed service's identities
   and builds a path to them — a path that ends there is an `Anchored::listed`, reported as listed —
   and only where no listed service gave the word builds one to the host's own anchors, where a path
   that ends is *locally valid*. A listed identity that is the signer's own certificate closes a path of no
   certificates, but only where that certificate is current at the instant asked
   (`EndEntityAnchors::Current`, refused otherwise with `PathRefusal::NotCurrent`), and its
   revocation is still owed to a host that requires good revocation: the reader's verdict is
   §12.8.3.4.5 (b)'s RFC 5280 validation, which asks the signer's validity whoever lists it (ADR
   4059). That revocation is asked through the certificate the document carries whose key signed
   the signer's (`trust.rs::anchor_revocation`, ADR 4160), and the key is all that binds it: RFC
   5280 section 6.3.3 (f) wants a list's issuer to reach the signer's anchor, no path ends at an end
   entity, so nothing validates that issuer's own certificate or asks its status — and the
   sentence a reader is shown says so (ADR 9238).
2. **The path is built and validated, under bounds.** `crates/pdf-signature/src/trust.rs::validate_constrained`,
   which the signer's path reaches through `Signature::trust_beside`, searches depth-first from the signer's certificate upwards through the certificates the file
   carries — the signature's own, then §12.8.4's store's `/Certs` (ADR 4160), which
   `crates/pdf-signature/src/signature.rs::StoredCertificates` parses once per document, each
   distinct certificate once, and lends to every validation of every signature (ADR 6008) —
   bounded by `MAX_PATH_LENGTH`, `MAX_CANDIDATES` and `MAX_STEPS`, with no certificate
   twice in one path. The candidates are chosen by name before their bound is applied:
   `crates/pdf-signature/src/trust.rs::issuers_by_name` keeps, in that order, each certificate whose
   subject is the signer's issuer, an indirect CRL's issuer, or the issuer of one already kept, for as
   many levels as a path may hold, and `MAX_CANDIDATES` is then the first of those. A certificate no
   such chain of names asks for could stand on no path the search tries, so none is lost, and
   unrelated certificates listed before the issuer cannot push it out of the bound (ADR 6054).
   `MAX_STEPS` bounds two counts apart: the certificates the walks validate,
   which is what a report calls *examined*, and the certificates placed on prospective paths, since
   a search no anchor's name ever closes runs no walk at all. A candidate whose chain of names
   reaches no anchor within the path's remaining length is not placed
   (`crates/pdf-signature/src/trust.rs::reach`, names only, so it never prunes a path the walk
   would accept; ADR 6005). A search that `MAX_STEPS` stopped with work left, or that had more
   named candidates than `MAX_CANDIDATES` admitted, and validated no path, is `Trust::Cut` with its
   `SearchBound` — `Steps`, named first because such a search had not finished even its candidates,
   or `Candidates { named }` — and the first refusal kept beside it: a cut wins over `Refused`,
   because what the bound left unexamined may hold a path that validates. A path longer than
   `MAX_PATH_LENGTH` is not a cut; it is the shape of a path (ADR 6054). Each certificate is checked in section 6.1.3's lettering — its signature under
   the working key (the same five families as stage 2, through
   `crates/pdf-signature/src/certificate_signature.rs::verify`, which also checks every OCSP
   response's and CRL's signature), its validity period at the instant asked,
   its issuer name, `basicConstraints`, path length, `keyUsage` — and **a critical extension this
   reader does not recognise is a refusal** (step (o)). The signer's own certificate is asked one
   more thing, because the path is asked for a use: `trust_as_of` and `Signature::trust` pass
   `Purpose::DocumentSigning`, so a `keyUsage` that asserts neither `digitalSignature` nor
   `nonRepudiation` — RFC 5280 section 4.2.1.3's two bits for a key that verifies signatures other
   than on certificates and CRLs — is `PathRefusal::KeyUsageForbidsDocumentSigning` (ADR 9335), and an
   `extKeyUsage` that names nothing but TLS authentication, time stamping or OCSP signing is
   `PathRefusal::ExtendedKeyUsageForbidsDocumentSigning` (section 4.2.1.12, ADR 9705). The policy tree of sections 6.1.2 to 6.1.5
   is processed too (`crates/pdf-signature/src/trust/policies.rs`), and so are the name constraints
   on directory names, `rfc822Name`, `dNSName`, URIs and IP addresses
   (`crates/pdf-signature/src/trust/names.rs`), under the initial inputs `PathInputs` carries.
   The signer's path is asked under section 6.1.1's defaults for its inputs (c) and (e) to (i) —
   `any-policy`, every flag clear, no initial subtrees, as `validate_for` and `validate_path` pass
   them — with only the revocation issuance's basis and the treatment of a signer that is itself
   an anchor set by the caller (`notes.rs`'s `trust_as_of`), so a path no certificate on it
   constrains validates as one asked with no inputs at all; a signature
   policy's trust point supplies inputs of its own (stage 4, ADR 2724). Names are *chained* by
   comparing their encoded bytes, so a mistake fails a path that should chain and never joins one
   that should not.
3. **Revocation comes from the file, and absence is never good.** RFC 5280 section 6.1.3 (a)(3) is
   answered from §12.8.4's document security store
   (`crates/pdf-signature/src/signature/security_store.rs::security_store`, read once per document,
   each stream object decoded once however many `/VRI` entries name it, ADR 6006; each decode stops
   at `der::MAX_VALUE`, the store's total at `MAX_STORE_BYTES` and its references at
   `MAX_STORE_REFERENCES`, and what a bound stopped is named — `StoreRefusal::PastTheValueBound`,
   `StoreRefusal::PastTheStoreBound`, `StoreRefusal::MoreEntriesThanRead` — rather than read,
   ADR 6007)
   and from the signature's own `adbe-revocationInfoArchival` attribute
   (`crates/pdf-signature/src/revocation.rs::archived`) — and, where a reader asked a host to fetch
   it, from what the locations answered that the certificates name — and, for an indirect list
   whose signer nothing has validated, that list's own `authorityInfoAccess` names, which the
   host's question tells apart (ADR 4247) — handed in as
   `Command::RevocationMaterial` and kept beside the document only where it reads as the CRL, the
   OCSP response or the certificates its location names (`crates/viewer-core/src/viewer/navigation.rs`,
   `notes.rs`'s `RevocationKind::reads`; ADRs 4201, 8366), and written into the document's store
   only by the save `Command::SaveRevocation` asks for, whose mark is set once that file is written
   (ADRs 4215, 9198); the host fetches each location once and
   at most sixteen a request (ADR 8367). Where the person lets this machine remember, what a location
   answered is kept while it is in force and handed in the same way at a later opening, before anything is said of the signatures
   (`crates/viewer-host/src/issuers.rs`, ADR 11523). `crates/pdf-signature/src/revocation.rs::status`
   asks every applicable OCSP response and CRL about one certificate, and the path's search asks it
   of each certificate in turn. The latest issued instance
   decides (ETSI EN 319 102-1 clause 5.2.6.4 step 4), except that a revocation for any reason but
   `certificateHold` stands whatever was issued after it, because RFC 5280 section 5.3.1 makes the
   hold the one reversible reason. A hold is `Undetermined::OnHold` (INDETERMINATE/TRY_LATER), not
   revoked, and withholds the word whatever the host accepts. The path's answer is then the worst
   over its certificates (`crates/pdf-signature/src/revocation.rs::worst`), and `Trust::Anchored`
   carries every certificate's own answer beside it, because the verdict sets a revocation aside for
   its date and one certificate's date says nothing of another's (ADR 9704). An OCSP response signed
   by a delegate counts only where the delegate's certificate was valid at the response's
   `producedAt` (`Undetermined::ResponderNotValidWhenItAnswered`, ADR 9706). A list from the
   certificate's own issuer that states an issuing distribution point, critical or not, and whose
   scope takes the certificate under no point says nothing about it
   (`Undetermined::ScopedByDistributionPoint`, RFC 5280 section 6.3.3 (b)), and a delta list is set aside because
   `use-deltas` is false here, said as `Undetermined::DeltaNotApplied` where nothing else answers (ADR 8629). The times the
   report states for the signer's certificate come from those same lists, by the same section 6.3.3 (b) test (ADR 8630), and from the OCSP responses that name its issuer as well as its serial number (ADR 9706). A value
   no scheme could have written, and an algorithm of another family than the issuer's key, are
   nobody's signature and are not reported as one that was not checked (ADR 10381). One whose
   signature this program could not check is reported as what a list under the issuer's name states, not
   as the issuer's statement (ADR 10359), and a carried certificate counts as the issuer only where it
   signed the signer's (ADR 10360). A store that repeats the same bytes is read
   once (`Material::read`, ADR 3939), and the signature's archive joins it through an index, each item
   compared only with those sharing its signed bytes and signature value (`Material::absorb`, ADR 8782). A certificate no material covers is `Revocation::Unknown`,
   never `Revocation::Good`; a `Revoked` does not need a fresh list, because a revocation is a
   statement its issuer made and an expiry window does not withdraw it (ADR 1067). Nothing here
   opens a socket.
4. **The instant is proven, not read.** `viewer-core`'s `notes.rs::signatures` asks the path at a
   `BestSignatureTime`, which `notes.rs::time_it_is_judged_at` chooses: the reader's clock, unless something proved the signature existed earlier —
   a §12.8.5 document timestamp that vouches for it (`timestamp.rs::Link::vouches_for`: its range
   covers every byte up to the signature's end and its imprint is the digest of that range, ADR
   9039), or the signature's own RFC 3161 timestamp attribute — and
   then the earliest proven moment, which is ETSI EN 319 102-1 clause 5.5.4's rule. A token's
   `genTime` becomes an instant only when its own signature verifies and its own path reaches an
   anchor — a document timestamp's through `crates/pdf-signature/src/timestamp.rs::established`,
   the signature's own through `timestamp.rs::signature_timestamp_established`, which
   `notes.rs`'s `signature_timestamps_instant` asks only of a token whose imprint covers this
   signature's value (`SignatureTimestamp::covers_the_signature`) — and §12.8.5's chain of document
   timestamps is established from the outside in, each earlier token asked about at the instant the
   nearest one over it that vouches for it established (`crates/pdf-signature/src/timestamp.rs::chain`,
   ADRs 1071, 9039). An established instant is used only where `timestamp.rs::Time::usable` lets it
   be: §12.8.3.4.8 drops a token's time where any certificate of its authority's path was revoked for
   a compromised key or for no stated reason, or for another reason before the token (ADR 9704).

The answer is `Trust`. `Trust::Anchored` carries the path's length and what the material said about
revocation; `NoPathToAnyAnchor` and `Refused` say how far the search got, and `Cut` that a bound
stopped it before it could say there is no path. **None of its variants
says *trusted***: a path that reached a host's anchor is a path that reached a host's anchor.

```mermaid
flowchart TD
    HOST["--trust-anchors: a directory the host reads<br/>viewer-host/src/policy.rs"]
    POLICYIN["Command::Trust: TrustPolicy, anchors, trusted lists and acceptance"]
    NONE["no anchor and no trusted list: Trust::NoAnchorSupplied, nothing more asked"]
    WHEN["BestSignatureTime: the clock, or the earliest proven moment<br/>timestamp.rs::chain, timestamp.rs::established"]
    STOREDCERTS["StoredCertificates: the store's /Certs, parsed once per document<br/>ADR 6008"]
    SEARCH["trust.rs::validate_constrained: depth-first, bounded<br/>candidates chosen by name before MAX_CANDIDATES, issuers_by_name, ADR 6054<br/>MAX_PATH_LENGTH, MAX_STEPS over validations and placements<br/>pruned by reach, ADR 6005"]
    CHECKS["section 6.1.3 per certificate, the policy tree and the name constraints<br/>pdf-signature/src/trust/policies.rs and names.rs, ADR 2724; unknown critical extension refused"]
    STORE["security_store.rs::security_store and revocation.rs::archived<br/>each stream decoded once, under der::MAX_VALUE and MAX_STORE_BYTES, ADRs 6006, 6007"]
    REVOKE["revocation.rs::status, the worst over the path<br/>absence is Unknown, never Good"]
    ANSWER["Trust: Anchored, NoPathToAnyAnchor, Refused, Cut with its SearchBound"]

    HOST --> POLICYIN
    POLICYIN -->|"empty"| NONE
    POLICYIN -->|"anchors or lists read"| WHEN --> SEARCH --> CHECKS --> ANSWER
    STORE --> REVOKE --> CHECKS
    STORE --> STOREDCERTS --> SEARCH
```

**Maintenance note.** Depends on: `crates/pdf-signature/src/trust.rs` (`validate_constrained`,
`issuers_by_name`, `reach`, `SearchBound`, `Purpose::DocumentSigning`, `anchor_revocation`), `crates/pdf-signature/src/trust/policies.rs`, `crates/pdf-signature/src/trust/names.rs`,
`crates/pdf-signature/src/revocation.rs`, `crates/pdf-signature/src/certificate_signature.rs`,
`crates/pdf-signature/src/signature/security_store.rs`, `crates/pdf-signature/src/timestamp.rs`
(`Time::usable`), `crates/pdf-signature/src/trusted_list.rs` (`listed_anchors`),
`crates/pdf-signature/src/signature.rs` (`trust`, `trust_beside`, `StoredCertificates`,
`with_stored`), `crates/viewer-core/src/notes.rs`
(`signatures`, `time_it_is_judged_at`, `verdicts`, `BestSignatureTime`'s use, `listed_or_local`, `candidates`, `trust_as_of`, `signature_timestamps_instant`),
`crates/viewer-core/src/command.rs` (`Trust`, `RevocationMaterial`), `crates/viewer-host/src/policy.rs`,
`crates/viewer-core/src/viewer/navigation.rs` (`revocation_material`),
`crates/viewer-host/src/revocation_fetch.rs`,
`crates/pdf-signature/src/verdict.rs` (`Anchored::listed`), ADR 1039, ADR 1067, ADR 1071, ADR 2724,
ADR 2834, ADR 3939, ADR 4059, ADR 4160, ADR 4201, ADR 4247, ADR 6005, ADR 6006, ADR 6007, ADR 6008, ADR 6054, ADR 8366, ADR 8367, ADR 8629, ADR 8630, ADR 8782, ADR 9039, ADR 9198, ADR 9238, ADR 9335, ADR 9704, ADR 9705, ADR 9706, ADR 11523 and ADR 11537. Redraw
it when anything here opens a socket, when a default anchor set appears, when the store or its
certificates start being read more than once per document, when the candidates stop being chosen
by name before their bound or a cut search stops saying so, when name chaining stops being byte comparison, when the defaults the signer's path is
asked under change, or when the instant is chosen by another rule.

## Stage 4 — the signer's policy (`pdf-signature`)

**Question answered:** what did the signer commit to beyond the bytes, and does this signature keep
those commitments?

§12.8.3.4.4's explicit-policy profile requires a `signature-policy-identifier` signed attribute and
hands its rules to ETSI EN 319 122-1 clause 5.2.9, and it closes on the validator's duty: conforming
signature handlers "shall enforce signature policy constraints". A policy is an identifier the
signer signed, a hash of the policy's document, and — optionally, in an *unsigned* store — the
document itself.

1. **Which policy, and whether the signer committed to a document.**
   `crates/pdf-signature/src/policy.rs::SignaturePolicy` is read by `Signature::signature_policy`
   only for a signature that states the attribute; one under no explicit policy owes this stage
   nothing. `PolicyHash` keeps apart a digest the signer stated and an all-zero one, which clause
   5.2.9.1 defines as the signer saying the digest is not known.
2. **Whether the stored copy is that document.** The store is unsigned, so a stored copy is
   anybody's until `SignaturePolicy::binding` compares its digest with the one the signer signed. A
   match is decisive; a mismatch is `Binding::DoesNotMatchTheStoredOctets` carrying the
   specification the file named, **not** an alteration, because the specification may prescribe a
   canonicalisation before hashing that this program does not perform (ADR 1219). Each notice the
   signer meant to be shown at validation is shown.
3. **Where a copy is published, the host may fetch it.** A URL qualifier names one, and
   `SignaturePolicy::published` becomes `Event::SignaturePoliciesPublished` after the report's
   sentences; the windows fetch it under the reader's level (ADR 1738) — nothing in this crate reaches a
   network — and hand it back by `Command::PolicyCopy`. A fetched copy is held to the same binding
   (`SignaturePolicy::fetched_binding`, from the signature's own identifier and never from what a
   host says it stated) and enforced by the same readers through `policy_rules.rs::enforce_fetched`,
   which `notes.rs`'s `enforce_fetched_once` runs once per copy; a copy it does not bind is
   `NotEnforced::FetchedCopyNotBound`, and the report is worded again with the copy's findings
   (ADR 2624).
4. **A bound copy is enforced, one constraint at a time.**
   `crates/pdf-signature/src/policy_rules.rs::enforce` acts only on a stored copy that is bound —
   by the signed digest, or by the digest the document states over its own rules, which each
   syntax's reader re-computes — and that names the policy the signer named; anything else is a `NotEnforced` reason, said as one.
   `policy_rules.rs::Syntax` tells the three syntaxes apart and `enforce_copy` sends each to its
   reader: `Syntax::Tr102272` (ETSI TR 102 272's ASN.1) is read in place, `enforce_components`
   reads `Syntax::Ts1191723` (ETSI TS 119 172-3's ASN.1, ADR 2580), and `enforce_xml` reads
   `Syntax::Ts1191722` (ETSI TS 119 172-2's XML) into the same rules and binds it through its own
   digest over its canonicalised components, under Canonical XML 1.0, 1.1 or exclusive
   canonicalisation (ADRs 2604, 2644 and 2710). The ASN.1 documents are read under three budgets
   checked before anything is allocated: `MAX_POLICY_OCTETS`, `der::MAX_DEPTH` through the DER
   pre-pass `der::is_canonical` (which walks the whole document before a list is built), and
   `MAX_ENTRIES`; the XML document is read and canonicalised under the same octets, depth and
   entries, every element and every attribute charged to the entries before it is made (ADR 9126).
   Each constraint becomes a `Finding` whose `Verdict` is met, broken, or not
   evaluated — the signing period against `SignerFacts::of`'s instant (not evaluated where no
   signature timestamp established one), the mandated attributes, the
   certificate references, the commitment types, the signer's algorithms and minimum key length —
   and **a constraint this program cannot evaluate is said to be one, never counted as met** — the
   module's own rule, with the readings behind its findings recorded in ADR 2560. What is not
   enforced is a `NotEnforced` reason: no stored document, a copy not bound, a fetched copy not
   bound, an unreadable document, another policy's identifier, or an XML document whose
   canonicalisation method is none of the three the program computes (`CanonicalDigestNotComputed`)
   or whose components do not digest to the stated value (`CanonicalDigestDiffers`).
5. **The trust conditions are evaluated over the policy's own trust points.** A policy's trust
   points are not the anchors a host supplies for stage 3: the host decides whom the reader
   believes, the policy decides which hierarchies the agreement admits (ADR 1076). So
   `crates/pdf-signature/src/policy_rules/certification_path.rs` builds the signer's path a second
   time, through `trust::validate_constrained`, over every certificate the signature carries — the
   candidates chosen by name before the search's bound, as in stage 3, so certificates listed first
   cannot push the issuer out (ADR 6117) — to each trust point the policy states, under that point's
   own `pathLenConstraint`, acceptable policies and name constraints (ADRs 2714, 2724), and holds
   the path's certificate requirements and algorithm constraints against it. A time-stamp trust
   condition is evaluated the same way from the time-stamping authority's certificate; the
   revocation checks both conditions ask for are answered from the material beside the signature
   (`crates/pdf-signature/src/policy_rules/revocation_checks.rs`, ADR 2720); and an attribute trust condition is evaluated on
   the signer's attributes and their certificates (`crates/pdf-signature/src/policy_rules/signer_attributes.rs`, ADR 2787).
   A condition is met only where a path validated to a trust point; where an anchor this program
   could not examine might have met it, it is *not evaluated*, and so is one whose search a bound
   cut before any chain was found (`Found::Cut`, which wins over a refusal or no chain as
   `Trust::Cut` does in stage 3, ADR 6054). Such a verdict can withhold the
   word *valid* and never grant it (`under_policy`, stage 5). Named and not evaluated: the verifier
   rules of the policy's clause 6.5.2, which would have a verifier *add* attributes, and every
   extension of its clause 6.11.

The example states no policy, so this stage prints nothing for it. A signature that does gets a
line naming the policy and the binding, a line per notice, and then either the count of constraints
and one line per finding, or the one sentence saying why nothing was enforced
(`crates/viewer-core/src/notes.rs` `signature_policy` and `policy_constraints`).

```mermaid
flowchart TD
    ATTR["signature-policy-identifier, a signed attribute<br/>Signature::signature_policy"]
    POL["policy.rs::SignaturePolicy: identifier, PolicyHash, Store"]
    BIND["SignaturePolicy::binding: the stored copy's digest against the signed one"]
    PUB["SignaturePolicy::published, then Event::SignaturePoliciesPublished<br/>a host's fetch, ADR 1738"]
    FETCHED["Command::PolicyCopy: enforce_fetched, bound by SignaturePolicy::fetched_binding<br/>ADR 2624"]
    PARSE["Syntax: PolicyDocument::parse (TR 102 272), enforce_components (TS 119 172-3), enforce_xml (TS 119 172-2)<br/>under MAX_POLICY_OCTETS, der::MAX_DEPTH, MAX_ENTRIES"]
    ENFORCE["policy_rules.rs::enforce: bound, and the same identifier"]
    PATHS["trust conditions over the policy's own trust points<br/>certification_path.rs, revocation_checks.rs, signer_attributes.rs<br/>ADRs 2714, 2720, 2724, 2787"]
    NOT["NotEnforced: no copy, not bound, a fetched copy not bound, unreadable, another policy, a canonical digest not computed or differing"]
    FIND["Finding per constraint: met, broken, not evaluated"]

    ATTR --> POL --> BIND --> ENFORCE
    POL --> PUB --> FETCHED --> ENFORCE
    PARSE --> ENFORCE
    ENFORCE -->|"Enforcement::Enforced"| FIND
    PATHS --> FIND
    ENFORCE -->|"Enforcement::NotEnforced"| NOT
```

**Maintenance note.** Depends on: `crates/pdf-signature/src/policy.rs` (`fetched_binding`),
`crates/pdf-signature/src/policy_rules.rs`, `crates/pdf-signature/src/policy_rules/ts_119_172_2.rs`,
`crates/pdf-signature/src/policy_rules/ts_119_172_3.rs`,
`crates/pdf-signature/src/policy_rules/canonical_xml.rs`, `crates/pdf-signature/src/signature.rs`
(`signature_policy`), `crates/viewer-core/src/notes.rs` (`signature_policy`, `policy_constraints`, `enforce_fetched_once`),
`crates/pdf-signature/src/policy_rules/certification_path.rs`,
`crates/pdf-signature/src/policy_rules/revocation_checks.rs`,
`crates/pdf-signature/src/policy_rules/signer_attributes.rs`, `crates/pdf-pki/src/der.rs`,
`crates/pdf-signature/src/trust.rs` (`validate_constrained`), `crates/viewer-core/src/command.rs`
(`PolicyCopy`), `crates/viewer-core/src/viewer/navigation.rs`, ADR 1076, ADR 1219, ADR 1738, ADR 2560,
ADR 2580, ADR 2604, ADR 2624, ADR 2644, ADR 2710, ADR 2714, ADR 2720, ADR 2724, ADR 2787,
ADR 6054, ADR 6117 and ADR 9126. Redraw
it when a fourth syntax is read, when a fetched copy stops being held to the stored copy's binding,
or when a broken constraint stops withholding the verdict of stage 5.

## Stage 5 — the verdict, and the sentences a reader is shown (`pdf-signature`, `viewer-core`, the window)

**Question answered:** when may the program say *valid*, and how does every answer reach a person?

1. **The word is a type.** `crates/pdf-signature/src/verdict.rs::Valid` has no public constructor
   and no public field. `Verdict::reached` is the only function that makes one, and it takes an
   `Anchored`, which `Anchored::of` and `Anchored::listed` make only from `Trust::Anchored` — the
   second where the anchors were a trusted list's service identities. So a caller holding no anchor
   cannot reach the word by any path, including a wrong one (ADR 1076). Every `Valid` carries a
   `Standing` saying whose anchor ended the path: `Standing::Local`, *locally valid*, for one a
   host or an organisation chose, or `Standing::Listed` for a service a trusted list publishes,
   with what the list and the signer's certificate state about qualification — so a company's own
   certificate is never called valid in the words a supervisory body stands behind, nor called
   invalid (answer A800 item 3, ADR 2834). `notes.rs`'s `listed_or_local` (stage 3) calls
   `Verdict::reached` itself with an `Anchored::listed`, and otherwise `Verdict::of`, which makes an
   `Anchored::of` from the trust and without an anchored path is a `Reservation` naming why — no
   anchor, no path, the search cut at its bound (`Reservation::PathSearchCut`, ADR 6054), the path
   refused.
2. **The checks run in §12.8.1's order, and the first failure is the answer.** `Verdict::reached`
   asks question 1 (`Changed` stops it as `Reservation::TheDocumentChanged`; every variant but
   `Unchanged` and `UnderTheSignersKey` stops it as `Reservation::ChangeNotDecided`, so
   `NoDigestOfTheDocument` is a change not decided; `UnderTheSignersKey` does not stop it, since
   question 2 answers it — unless question 2's verification is over something other than the
   document's bytes, which is again `ChangeNotDecided`),
   then reads the `Binding` of stage 1 — `Reservation::RangeLeavesBytesUnsigned` where the range
   hides bytes, and `Reservation::ChangedAfterSigning` where the later changes are `binding::Later`
   `NotPermitted`, `NotRanked` or `NotCompared` (or `NotExamined`, where bytes follow the range of a
   signature that states no transform and the two states could not be compared) against §12.8.2.2's Table 257, the `/P` of
   §12.7.5.5's Table 236 in the signature's own field's `/Lock` (`signature.rs::field_lock_of`,
   ADR 5669), §12.8.2.3's Table 258 or §12.8.2.4's FieldMDP (ADR 3937). The level and the rights ranked against are the ones the
   **signed revision** states, not the current file: `signature.rs::certification` reads the `/P`
   of the `DocMDP` transform in the signature's own `/Reference` (§12.8.1 makes that transform what
   certifies; `/Perms` adds prevention), and `signature.rs::usage_rights_of` reads Table 258's
   parameters from the `/UR3` that revision's `/Perms` names, each asked of
   `Comparison::signed_revision`, because the signed range "is known to correspond to the state of
   the document at the time of signing" (§12.8.2.2.2). Where the two states cannot be compared that
   revision is still opened alone (`revision.rs::signed_revision`), and the signer's name, reason and
   time come from it too (`signature.rs::as_stated_in`, ADR 9701); only where it states none, or
   does not open, is the current file's reading used. Two things neither table names are admitted and said beside the ranking: an object that only says
   when the document was last changed (ADR 10342), and a developer extension declared beside validation
   material by the update that added it (ADRs 10343, 10357); an entry of the file trailer that changed
   is named as that. A page added from a template is admitted only where it is the template's stream by
   stream and under its own page tree node (ADR 10358), and two objects that each erase what the other
   said by trading dates are a change (ADR 10356). What changed is ranked by what each object was
   in the signed revision and by every way that revision reaches it
   (`crates/pdf-signature/src/revision/reach.rs`), never by what the update calls it. The comparison starts from every difference between the two states, the trailer's among them,
   and each is unplaced until an admission has looked at it (ADR 10378). What an added signature
   field, annotation or button has to name is admitted with it by its own table (ADR 10434),
   items chosen in a list and a rich text value are filling in (ADR 10435), the first two also where they are
   objects of their own (ADR 11185), a second seal is
   counted wherever it may show (ADR 10436), and what a field's `/AP` names is an appearance or it
   is a change (ADR 10440). A `/DV` that is the field's own signature goes with it (ADR 10594), and one
   signature that two fields show at two places is no signature applied, and is named as that
   (ADR 10596). Table 225's `/SigFlags` changed with no signature applied to
   account for it is named as that and permitted by no level (ADRs 10437, 10597). An object that revision names and does not define was null there (§7.3.10), so one an update supplies under its
   number is ranked by what it was named for (ADR 9830), a `/P` or `/Pg` that only names a page
   excepted. An object the update adds that nothing in the document leads to is no change (ADR 9957),
   and two states whose reading has no one answer are not compared (ADR 9959), nor are two whose
   objects lie over one another and would be read many times the file (ADR 10160), nor are two where
   an object the signed revision states has another place in the update that a reader may follow
   (`crates/pdf-signature/src/revision/unread.rs`, ADR 11112). A later update that
   dropped `/Perms` or loosened `/P` therefore weakens nothing, and what it changed is said beside the ranking (ADRs
   4058, 4063) — then question 2, then what the document's material said about revocation, then the host's
   `Acceptance` where that material decided nothing, then the document timestamps. A revocation that
   took effect after the signature is *proven* to have existed does not reach it (ETSI EN 319 102-1
   clause 5.5.4) — and the reader's clock is not a proof, so without a token it does. That is asked
   of each certificate on the path by itself (`verdict.rs::revocation_reserves`, ADR 9704). Two checks
   run after the word is reached, and each can only withhold it, never grant it.
   `Verdict::under_policy` takes stage 4's findings and turns a `Valid` into a `Reservation` naming
   the first broken constraint of a bound policy, because §12.8.3.4.4 says handlers "shall enforce
   signature policy constraints"; a constraint that was not evaluated changes nothing (ADR 2560).
   `Verdict::under_suites` then holds ETSI TS 119 312's assessment of the signature's algorithms
   and key against the `TrustPolicy`'s `SuiteConstraint`, which by default withholds the word for
   a suite the specification no longer admits (ADR 4011). An RSA key past Table 6's end date still
   counts while a certificate that clause 8.4 lets run until the end of 2028 does, and a method that
   only ran out is told from one no table lists (ADR 11615).
   viewer-core's `crates/viewer-core/src/notes.rs::Compared` takes the comparison of the current file
   with the signed revision once per signature, gives its `later` to the verdict's `Binding`, and
   words the same comparison in `modifications` (including `ranked_by_field_mdp`), so the sentence
   and the reservation come from one comparison. It also names a field the changes left showing other words than its
   value, read back from its appearance (`crates/pdf-model/src/shown_value.rs`); that withholds nothing (ADR 11180). One refusal withholds nothing: a range covering the
   whole file has no update after it, so where the comparison was refused only because this reader
   rebuilt the file's table by scanning, `later` is `None` and `modifications` says why (ADR 8673).
3. **Every answer becomes a sentence, and no sentence says more than its answer.**
   `crates/viewer-core/src/notes.rs::about_one` words one signature as a sequence of calls, one
   family of sentences each (ADR 8766): who signed, why and when (`signer_note`: the name in the signer's certificate and the time in the
   signature, and `/Name` and `/M` only where the signature states none, ADR 11111; a time stamp is
   introduced as one and asked for no verdict, ADR 11113); what the range
   leaves out (`coverage_note`, `range_notes`); the direct-object rule for a signature dictionary
   (`indirect_values_note`); then `verdicts`, which words `Integrity` (`changed`) and
   `Authenticity` (`verifies`), and — only where a host named an anchor or a trusted list — the
   verdict with the instant it was asked at and on whose word, and, where the word is said, what became of the
   document after the bytes the signature covers (`Compared::since`, ADR 11110): the digest speaks for those
   bytes alone; then what the reference dictionary
   asks of a validator (`reference_dictionary_notes`); and, where the value reads as CMS, the
   revocation attribute and the signature's own timestamp (`carried_attribute_notes`), §12.8.3.4's
   PAdES departures (`pades_departure_note`) and profile (`pades_profile_note`), stage 4's policy
   (`signature_policy`) and the signing-certificate attribute (`signing_certificate_notes`).
   After every signature, `signatures` adds what the security store, the document timestamps, the
   trusted lists, the fetched material and the anchors came to — the store's §12.8.4.4 entries each
   attributed to the signature whose Table 261 key it is, computed over that signature's
   `/Contents` (`Vri::names`), or said to name none (ADR 9336) — and a closing paragraph naming the three questions and which of them were asked —
   **keyed on the anchors and lists that read, not on what a host handed over**, so a directory of files none of
   which is a certificate does not make the paragraph claim the third question was asked.
4. **The report waits for the first page.** Nothing here is on the launch path: digesting the signed
   ranges reads nearly the whole file and draws nothing (principle 2, ADR 1044). Every window keeps
   a `crates/viewer-host/src/report.rs::Due`, armed when a document opens, and once the window has
   presented a frame `Due::after_a_frame` says the report is due: the `quorra` window then sends
   `Command::Report` itself (`crates/viewer-ui/src/bin/quorra/surface.rs`), and the native windows
   send the two commands `report.rs::owed` names. A file that states an earlier revision is also
   reported on a thread of its own, and says nothing while it waits, since nothing says that it was
   signed (ADR 10466). A document holding a PAdES signature is
   reported by the first `Command::Presented` too, §12.8.3.4.5's open, unless `Command::Report` was
   answered first, so the sentences are said once (`crates/viewer-core/src/viewer/scripts.rs::presented`,
   ADR 9942); and a confined window whose worker was replaced opens the same file with
   `Command::Reopened`, which says none of them again (ADR 9939). `crates/viewer-core/src/viewer/navigation.rs::report_the_document`
   answers with `Event::Reported` with no page, where there is anything to say; where there is not, a
   window that kept a row for it asks `Viewer::report_is_made`, through the `Seat` it holds, as every window asks its viewer (ADR 11565). In a window that
   makes reports beside the document (`Viewer::reports_beside`, which every one here does) that
   answer is first one sentence, that the signatures are still being checked: the report is made by a
   `Preparation` on another thread and said when it is handed back, so no scroll or key waits for a
   digest (ADR 10232). It is built by
   `crates/viewer-core/src/open/deferred.rs::about` — a `OnceLock`, so a second asking is free,
   which `forget_about` drops when `Command::Trust` changes whom the reader believes or a fetched
   policy copy arrives, or revocation material that reads as its kind (ADR 8366); a report that was being made under what has been dropped is dropped with it and made
   again. Every window prints each sentence as a `note:` line
   (`crates/viewer-ui/src/bin/quorra/dispatch.rs`, `crates/viewer-host/src/native_window.rs`), and *Notices* has
   them by what they are about: `Viewer::report` cuts the report into topics (`crates/viewer-core/src/told.rs`),
   and `crates/viewer-host/src/message_line/told.rs` makes one entry of each signature, the result and its reason
   first and the sentences beneath it as facts, without the brackets that state a source
   (`crates/viewer-host/src/plain.rs`, ADRs 11304, 11307, 11337), and
   of the sentence that the signatures are still being checked one entry for each document, however often it was said
   (ADR 11390).
5. **One line above the page says it to anybody.** The same walk over the signatures leaves a value beside
   the sentences: for each signature of a person, who signed, the date it states and each thing the check found
   against it, a `Finding`, the gravest first (`notes.rs::signed_by`, `crates/viewer-core/src/signed.rs`,
   `crates/viewer-core/src/facts.rs`, ADR 11337), and the certificate, by which the signer is offered as somebody a copy
   can be made for (ADR 11547). A usage rights signature and a time stamp
   are no person's word: the line does not speak of them, and *Notices* says whose word they are. Whatever keeps the
   verdict from being a `Valid` is a finding, and `Outcome::Confirmed` is a signature with none, so the line
   cannot say more than the verdict does. A window words each finding once and says the gravest, how many
   signatures do not hold and whose (`crates/viewer-host/src/message_line/signed.rs`, reached through
   `crates/viewer-host/src/message_line/about.rs`, ADRs 11213, 11338). The same line tells the first change to a
   signed document, once (ADR 11339), but where the change is one the certifying signature forbids: that is asked before it is made, with
   *Work on a Copy without Signatures* as the third answer, and after a yes the line does not say it again (ADR 11520). A check that lasts longer than a second is said there meanwhile, and a line a person
   hid comes back with *Show Hidden Notices* (ADR 11528). Where nobody has asked the issuer whether a certificate was withdrawn, the line offers
   it and says what came back (`crates/viewer-host/src/issuers.rs`, ADR 11487). Where files are remembered, an answer that settled something is kept until the issuer has the next
   one ready, is handed in again before the line is said, and is checked as if it had just come; the line says which day it is of
   (`crates/viewer-host/src/remembered/answers.rs`, ADR 11523). Two things a
   window does elsewhere would leave the line unread: a signed document does not take the whole screen by its own wish (ADR 11490), and one
   changed since it was signed is printed only after a question in the line (`crates/viewer-host/src/message_line/on_paper.rs`, ADR 11491).
6. **A strip beside the page says it at the place.** Each signature has a plate there, with the name and the outcome of item 5 and tied
   to its box (`crates/viewer-core/src/signature_marks.rs`, `crates/viewer-host/src/signature_strip.rs`, ADR 11427). It stands outside
   the page, because a page can draw any box and §12.7.5.5 keeps a validation status out of the field's appearance. What only looks
   signed has a dashed plate, and *Is This Signed?* always answers (`crates/viewer-host/src/signature_strip/card.rs`, ADR 11428).
   Where the name typed into `/Name` is not the certificate's, the card says both (ADR 11466). A window over the C interface is
   given the same strip, the flags of item 7 with it, as plates, lines and words, and decides nothing of it
   (`crates/viewer-ffi/src/window/signatures.rs`, ADR 11471).
7. **Then the window asks where the pages were changed.** Item 2 ranks objects; a person wants to know which sum. Once the report is
   made, a window with a strip has every version that was signed compared with the file, in a process of its own and the pages in view
   first (`crates/viewer-host/src/native_window/changes_since.rs`, `crates/viewer-host/src/signed_changes.rs`, ADRs 11435, 11436).
   Each place that is another gets a flag in the strip, with what was signed there, and the line of item 5 says the whole in one
   sentence, with *at least* until every page was looked at (`crates/viewer-host/src/signature_strip/flags.rs`, ADRs 11463, 11464).
   Where a person has put the pages in another order since, the places are those of other pages, and the file is compared again once it is saved (ADR 11675).
   None of it changes the verdict. D and Shift with D go from one such place to the next, in the order of the pages
   (`crates/viewer-host/src/signature_strip.rs::next_change`, ADR 11508), and while V is held the page stands as it was signed, in its own
   place and at its own size, and the line of item 5 says that and nothing else (`crates/viewer-core/src/viewer/looking.rs`, ADR 11509). A version somebody signed has a violet frame wherever it is
   shown (ADR 11507), and *Save This Version…* writes its bytes exactly (ADR 11506).

The example's four lines are all `about_one`'s and `signatures`' wording: the signer, the
verification (which settles the digest, so `changed` is not said), the signature's own timestamp,
and the closing paragraph saying two of three questions were answered and that nothing here says
valid.

```mermaid
flowchart TD
    I["Integrity, stage 1"]
    A["Authenticity, stage 2"]
    T["Trust, stage 3"]
    LISTED["listed_or_local: Anchored::listed for a trusted list's service"]
    OF["Verdict::of: Anchored::of(trust), or a Reservation"]
    BINDING["Compared::later and Binding::of_range<br/>RangeLeavesBytesUnsigned, ChangedAfterSigning"]
    REACHED["Verdict::reached: question 1, the Binding, question 2, revocation, Acceptance, timestamps"]
    POLICY["Verdict::under_policy, then Verdict::under_suites: a broken constraint withholds the word<br/>ADR 2560, ADR 4011"]
    VALID["Verdict::Valid: the only route to the word, with its Standing: Local or Listed, ADR 2834"]
    RES["Verdict::Reserved: the first thing that stopped it"]
    WORDS["notes.rs::about_one and verdicts: changed, verifies, the verdict and its instant"]
    CLOSE["signatures: store, timestamps, anchors, the three questions"]
    EVENT["report_the_document: Event::Reported, page None"]
    WINDOW["the window: an entry for each signature in Notices, and one line for the worst<br/>a plate for each beside the page, and a flag for each changed place<br/>ADRs 11213, 11307, 11427, 11463"]

    I --> OF
    BINDING --> REACHED
    A --> OF
    T --> LISTED
    LISTED -->|"no listed service gave the word"| OF
    LISTED -->|"Anchored::listed"| REACHED
    OF -->|"Trust::Anchored"| REACHED
    OF -->|"otherwise"| RES
    REACHED --> POLICY
    REACHED --> RES
    POLICY --> VALID
    POLICY --> RES
    I --> WORDS
    A --> WORDS
    VALID --> WORDS
    RES --> WORDS
    WORDS --> CLOSE --> EVENT --> WINDOW
```

**Maintenance note.** Depends on: `crates/pdf-signature/src/verdict.rs`,
`crates/viewer-core/src/notes.rs` (`about_one` and the functions it calls, `verdicts`,
`listed_or_local`, `changed`, `verifies`, `signatures`), ADR 8766,
`crates/viewer-core/src/open/deferred.rs`, `crates/viewer-core/src/viewer/navigation.rs`,
`crates/viewer-core/src/viewer.rs` (`Command::Trust`'s `forget_about`),
`crates/viewer-core/src/command.rs` (`TrustPolicy`'s `SuiteConstraint`),
`crates/viewer-host/src/report.rs`, `crates/viewer-ui/src/bin/quorra/surface.rs`,
`crates/viewer-ui/src/bin/quorra/dispatch.rs`, `crates/viewer-host/src/native_window.rs`,
`crates/pdf-signature/src/verdict/binding.rs`, `crates/pdf-signature/src/revision.rs`
(`Comparison::signed_revision`), `crates/pdf-signature/src/signature.rs` (`certification`,
`field_lock_of`, `usage_rights_of`, `as_stated_in`), `crates/pdf-signature/src/revision/reach.rs`, ADR 1044, ADR 1076, ADR 2560, ADR 2834, ADR 3937, ADR 4011,
ADR 4058, ADR 4063, ADR 5669, ADR 6054, ADR 8366, ADR 8673, ADR 9336, ADR 9701, ADR 9704, ADR 9830, ADR 9939, ADR 9942, ADR 10160, ADR 10232, ADR 11110, ADR 11111, ADR 11112, ADR 11113, ADR 11180, ADR 11185, ADR 11213, ADR 11304, ADR 11307, ADR 11337, ADR 11338, ADR 11339, ADR 11390, ADR 11427, ADR 11428, ADR 11463, ADR 11464, ADR 11466, ADR 11471, ADR 11487, ADR 11490, ADR 11491, ADR 11506, ADR 11507, ADR 11508, ADR 11509, ADR 11520, ADR 11523, ADR 11527, ADR 11528, ADR 11547, ADR 11565 and ADR 11615, `crates/pdf-signature/src/verdict/applicability/ts_119_312.rs` (`Assessment::withholding`), `crates/viewer-core/src/viewer/looking.rs`, `crates/viewer-host/src/issuers.rs`, `crates/viewer-host/src/remembered/answers.rs`, `crates/viewer-host/src/message_line/on_paper.rs`, `crates/viewer-ffi/src/window/signatures.rs`, `crates/viewer-host/src/signature_strip/flags.rs`, `crates/viewer-host/src/signed_changes.rs`, `crates/viewer-host/src/native_window/changes_since.rs`, `crates/viewer-core/src/signature_marks.rs`, `crates/viewer-host/src/signature_strip.rs`, `crates/viewer-host/src/signature_strip/card.rs`, `crates/viewer-host/src/plain.rs`, `crates/viewer-core/src/told.rs`, `crates/viewer-host/src/message_line/told.rs`, `crates/pdf-model/src/shown_value.rs`, `crates/viewer-core/src/facts.rs`, `crates/viewer-core/src/signed.rs`, `crates/viewer-host/src/message_line/signed.rs`, `crates/viewer-host/src/message_line/about.rs`, `crates/pdf-signature/src/signature/signer.rs`, `crates/pdf-signature/src/signature/security_store.rs`
(`vri_key`, `Vri::names`). Redraw it when a second function can make a `Valid`, when the
level or the rights stop being read from the signed revision, when the order of
`Verdict::reached`'s checks or the `Binding` it reads changes, or when the report moves in front of the first page.

## What the walk leaves out

The walk follows one signature through one window with no anchors. It does not follow:
§12.8.2.2.2's second step, which compares the signed revision with the current one object by object
and ranks what changed against `/DocMDP`'s level and `/UR3`'s rights
(`crates/pdf-signature/src/revision.rs`, worded by `notes.rs`'s `modifications`, ADR 1104); the
places on the page where two signed versions show something else, found in a locked worker of its own
(`crates/pdf-difference-worker/src/lib.rs`, asked by `crates/viewer-host/src/signed_changes.rs`, ADR 11435); the
restrictions those signatures place on what a reader may do, collected with the document's others
in `crates/pdf-model/src/restriction.rs` and decided at the levels `CLAUDE.md` gives the reader; a
signed document archived, whose signatures lose their values under a named loss
(`crates/pdf-archive-convert/src/signatures.rs`); the confined window, where the same commands
cross a process boundary (`crates/viewer-confined/src/protocol/command.rs`); and the arithmetic
inside each family, which is the reviewed packages' and `bigint.rs`'s seam. ADR 1020 says why
signatures are a crate of their own and not part of the document model, and the crate's own
`crates/pdf-signature/src/lib.rs` is the next document to open.

## Keeping this document true

Written for the round that changes the code, not for the one that reads this.

1. **The test is the floor.** `tools/conformance/tests/teaching.rs` reads this file and holds every
   `crates/…`, `raster/…`, `doc/…` and `tools/…` path to a file or directory that exists, every
   `path::name` pair to a file that contains `name`, every `ADR NNNN` to a record in `doc/adr/`,
   every diagram to its **Maintenance note**, and `doc/HANDOVER.md` and `doc/crate-map.md` to a
   pointer to this file. Run it with `cargo test -p conformance --test teaching`. A path inside a
   submodule or a directory git ignores is not one CI has, which is why the example's file is named
   by its name alone.
2. **The test cannot read a sentence.** A round that reorders `authenticity_of`'s steps, adds a
   `Reservation`, lets a host's anchors arrive by default, reads a fourth policy syntax, or changes how a
   policy finding decides the verdict reads the Maintenance notes above for the files it touched,
   redraws the diagram and rewrites the sentence beside it **in the present tense, as what is** (ADR
   1023), not as what changed.

   **The stamp holds the re-read** (A2193, ADR 5966). Every stage is stamped in
   `doc/teaching/stamps.tsv`, and a change to any file a stage's Maintenance note
   names fails `cargo test -p conformance --test teaching` until that whole stage, not the
   sentences near the diff, is read again, corrected and stamped with
   `TEACHING_STAMP='how-a-signature-is-verified.md#Stage n'`.
3. **The running example's lines were read off the tree.** A round that changes a sentence in
   `notes.rs` that the example prints opens `bug854315.pdf` in a build of `quorra` under Xvfb,
   with no `--trust-anchors`, and corrects every line above that moved. A line reasoned out
   rather than read off is the kind of sentence this section exists to catch.
4. **A new stage is a new section** with a diagram and a Maintenance note, in the order the walk
   takes it, and the count in `WALKS` rises with it.
5. **A claim that stops being true is deleted or corrected, not annotated.** The record of why is
   `doc/adr/` and `doc/history/`.
6. **A bug found while drawing a diagram is reported, not fixed in the same change**: the diagram
   says what the code does, and a bug is a gap between that and what the standard says.

## Run it

`bug854315.pdf` is in pdf.js's test corpus, the `doc/pdf.js` submodule
(`git submodule update --init doc/pdf.js`). Stage 2's answer for it, and the corpus's other
signatures beside it, print with

```sh
cargo test -p pdf-signature --test signatures every_corpus_signature_is_asked_whether_it_verifies -- --nocapture
```

whose line for the example is
`bug854315.pdf: UnderTheSignersKey / Verified { digest: Sha256, family: Rsa, key_bits: 2048, over: TheDocumentsBytes }`
— question 1 left to the key, and the key's answer over the document's own bytes. Stage 5's
sentences for it are held by

```sh
cargo test -p viewer-core --lib a_signature_over_the_documents_own_bytes_answers_both_questions_at_once -- --nocapture
```

which asserts the example's second `note:` line and that the question it answers is not also called
unanswerable. Both tests print `skipped` and pass where the submodule is not checked out, so read the
printed lines before taking a pass as a run. The window's own four lines are
`quorra bug854315.pdf` under Xvfb (`xvfb-run -a`), which prints the four `note:` lines of
[The running example](#the-running-example) once the first page is on the screen.
