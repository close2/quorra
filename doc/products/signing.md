# Digital signatures: how the common programs judge and make them, and how ours does

A digital signature answers one question for the person who opens the file: *may I rely on this?* This page says how other programs answer it,
where their answers mislead, and what ours says on the same files. The proposals are ADRs 10900 to 10926. Tags in brackets are rows of
[`signing-sources.md`](signing-sources.md); *seen* means the program ran here on our test documents. Words a program shows are in italics.

**What is right** is not taken from these programs. ISO 32000-2 §12.8 says what a signature covers and which later changes it permits, RFC 5280 how a
chain of certificates is followed, ETSI EN 319 102-1 which of three results a check has: passed, failed, or not to be decided.

## In short

- **Every program has three colours and none has the same three.** Red is a broken signature nearly everywhere. Yellow covers *I do not know this
  issuer*, *the page was changed since* and *I do not support this kind* alike.
- **The word *valid* is about the signed revision, and people read it as being about the page.** Of the programs seen, only LibreOffice puts the
  difference into its one line. Firefox drops it, Poppler leaves it to a missing line, and ours denies it in so many words.
- **People click *trust* to make a warning go away.** The most viewed threads in Adobe's forum are instructions for that [A-forum, A-forum2].
- **For companies Acrobat alone has a whole answer** (registry, plist, served settings), and it is hard to use.
- **Ours judges more strictly than any of the free programs, and shows the least.** The report is right in most of its details, runs to
  some twenty sentences, and arrives in a status line that is cut off after the second.

## 1. Judging one signature

### When, and where it is shown

| program | when | where |
|---|---|---|
| Acrobat | at opening, can be turned off [A-prefs] | a badge in the bar over the page, the panel at the right, the signature's box and its properties [A-validate] |
| Foxit | at opening, with the question about revocation [F-valid, F-prefs] | a message bar for certified files, the panel, an icon at the top left of the status box [F-valid] |
| PDF-XChange | on demand: until then *NOT VERIFIED* [X-forum] | the mark on the page, a pane |
| Nitro, Mac | at opening | a badge at the top right; a rest of the pointer tells more, a click opens the certificate [N-mac] |
| Power PDF | on demand, by the signature's menu [T-verify] | a message box |
| PDFelement | on demand, by the signature's menu [W-valid] | a dialogue |
| Okular | at opening | a bar over the page with a button to the panel [O-help, O-code] |
| LibreOffice Draw | at opening | a bar with *Show Signatures* (seen-L) |
| GNOME Papers | at opening, by its source | a bar, *Document has been digitally signed*, whose button opens a page of the properties [P-view, P-code] |
| Firefox | at opening | a button in the toolbar with a coloured mark, and a sheet under it. Off as delivered in 162 (seen-M) |
| Edge | at opening, on by default on Windows from 154 [E-policy] | an option to view the state; its words were not found |
| Preview, SumatraPDF | never [Y-2019, S-forum] | |
| ours | after the first page, on a thread of its own | the status line and the terminal |

### The states and their words

| case | Acrobat | Foxit [F-valid] | Nitro Mac [N-mac] | Okular [O-code] | LibreOffice (seen-L) | Firefox (seen-M, M-words) |
|---|---|---|---|---|---|---|
| all is well | *Signed and all signatures are valid* [A-forum] | check mark | green, *Pass* | *This document is digitally signed.* | blue: *This document is digitally signed and the signature is valid.* | green: *Document was signed with a valid digital signature* |
| the signed bytes are broken | *At least one signature has problems* by all that was read; the panel's words: not found | an icon of its own: altered or corrupted | red, *Fail* | *Some of the signatures could not be validated properly.* | red: *This document has an invalid signature.* | red: *Document has 1 invalid digital signature* |
| issuer unknown | *At least one signature has problems* [A-forum2] | an icon of its own: *unknown* | yellow, *Conditional Pass* | the same line as a broken one | yellow: *… the certificate could not be validated.* | orange: *Document signed with 1 certificate that is not trusted* |
| something was added after signing | *… but with unsigned changes after the last signature* [A-forum] | an icon of its own: changed, but valid | not found | *There have been changes since last signed.* | yellow: *… the document is only partially signed.* | **nothing** |

Three things to learn from it. LibreOffice says *partially signed* where it means *something was added afterwards*, which nobody will guess. Okular gives
a broken signature and an unknown issuer one and the same line. And Firefox's maker calls the time in `/M`, which the signer's own clock wrote, a
*Timestamp* [M-words].

### What goes wrong, case by case

- **Expired certificate.** Acrobat can judge at the time of signing, at a time stamp's time or now [A-prefs]. Firefox has a line for it with the date.
- **Revoked.** Acrobat, Foxit and Nitro ask; LibreOffice, given the revoked file with the list inside, said only *partially signed* (seen-L).
- **No answer about revocation, or offline.** Acrobat's switch asks that the check succeed *whenever possible* [A-prefs], from which
  we read that no answer lets the signature pass. Whether the person is then told was not found.
- **Weak algorithm.** LibreOffice and Poppler call a SHA-1 signature valid (seen-L, seen-P). The EU service judges by a dated table [D-doc].
- **Time.** Acrobat has the best words here: whether the time is from the signer's clock, stamped, stamped but not to be verified, or expired
  [A-validate].

## 2. Several signatures

All programs with a summary take **the worst result as the result of the document**. Firefox's source says so in as many words, and counts how many are
that bad [M-panel]. What that did with our files:

| file | right answer | Firefox 162 (seen-M) | LibreOffice 26.8.4 (seen-L) | Poppler 25.03 (seen-P) |
|---|---|---|---|---|
| three good | rely on it | orange, three not trusted (our root did not count there) | *is valid*, singular | three valid |
| three broken | do not | red, *3 invalid* | red | three mismatches |
| first good, two broken | the first person's version stands | red, *2 invalid* | red, no count | per signature |
| two good, one issuer unknown | two can be relied on | orange | yellow, does not say which | per signature |
| good, then the page's text replaced | the signed version stands, **this page is not it** | **no word of it** | yellow, *partially signed* | valid; one line is missing |
| certified, a field filled, then approved | rely on it; all of it was permitted | orange | yellow, *partially signed*: a false alarm | valid |
| certified *no changes*, then text replaced | do not | **no word of it** | yellow | **valid** |
| certified, comments allowed, a comment covers the amount | permitted by §12.8.2.2, and it must be said | **no word of it** | red | valid |
| good, then a comment | the signed version stands, a comment was added | **no word of it** | red: harsher than a replaced text | valid |
| a signature with a document time stamp | rely on it, for long | red: *could not be verified* | red | the stamp not verified |
| one empty field, never signed | nothing is signed | nothing | red, *invalid signature*: false | *not signed* |
| a signature taken out by an update | say so | nothing | *partially signed* | nothing |

- **Does the one line mislead?** Yes, in both directions. *At least one signature has problems* over two good and one unknown makes a person distrust the
  good two; *valid* over a page that was changed makes them trust the wrong text.
- **Which version did each person sign?** Acrobat: panel, menu of the signature, *Compare Signed Version to Current Version* [A-compare]. Foxit is the
  best found: *Click to view this version* opens the signed version in a tab of its own, named so, and the panel lists the later changes; a click on
  one goes to its place [F-version, F-panel, F-compare]. Okular numbers revisions in its panel. Firefox stacks the earlier ones as *Sub-signatures*.
- **Certified with approvals.** The certifying signature comes first [A-over; §12.8.1]. Foxit shows a message of its own for a certified file [F-valid].

**Better in specialised tools.** The EU's validation service gives each signature one of three results with a reason, and for PDF four checks no viewer
has: unnamed changes, **visible differences between the signed and the present page**, **annotations that lie over content**, and the number of pages
[D-doc]. Each can warn or fail, by policy.

## 3. Trust

### Lists

| list | who uses it | how it comes |
|---|---|---|
| Adobe's (AATL) | Acrobat | loaded every so often; asks before it installs [A-update, A-reg] |
| EU trusted lists | Acrobat [A-eutl], Power PDF with a button to refresh [T-trust], the EU service [D-doc] | loaded |
| Windows' store | Acrobat, off as delivered [A-reg]; Foxit by a switch [F-trust]; PDF-XChange [X-forum] | the system's |
| macOS keychain | Nitro [N-mac]. Acrobat for Mac: no such switch found | the system's |
| Mozilla's | Okular and LibreOffice through the store of a Firefox profile [O-help, L-help] | with the browser |
| Firefox itself | our test root, handed over by enterprise policy, did not count for PDF (seen-M); whether the policy was taken was not checked, and which roots count was not found | |

Edge does not say which it uses. Users report EU-qualified signatures as *Unknown*; that was read in a search extract only.

### Adding a certificate, and what the click does

Acrobat: signature, *Signature Properties*, *Show Signer's Certificate*, *Trust* tab, *Add to Trusted Certificates*, then boxes: trusted root, signed
documents, certified documents, and **under it moving content, privileged scripts, and privileged system operations** [A-trust]. One decision, *I know this person*,
stands beside another, *documents of theirs may run scripts with privileges*. Foxit's window says that a root one trusts is **never asked about
revocation again** [F-trust]. Nitro calls the list *Trusted Contacts* [N-contacts], the kindest word, and the most misleading: one trusts a
key, not a friend. Power PDF sends the person to the signer: *Verify Identity* [T-verify], which is the only right advice in the row.

### Company-wide

| way | who | notes |
|---|---|---|
| registry, group policy | Acrobat: some 150 kB of reference [A-reg]; Edge: one switch [E-policy] | *trust Windows' roots* is one value; some values can be locked |
| settings file from a server | Acrobat: an address, a certificate that must have signed the file, an interval [A-reg] | the best idea in the field: the file is signed |
| address book put beside the program | Acrobat, Windows and Mac [A-plan, A-plist] | a binary format |
| device management on a Mac | the system's certificate payload [Y-mdm]; Acrobat's own list does not follow it | |
| LDAP directory | Acrobat [A-dir, A-plan], Power PDF [T-trust] | for finding certificates, not for trusting |

The question of how to trust an internal authority *enterprise wide* is the most viewed one found [A-forum2]. The answer there is an address book file.

**Company seal, signing on a server.** Acrobat Sign has electronic seals and cloud signatures [A-cloud]. The EU service signs many documents and seals
[D-demo]. **Cards and tokens**: Acrobat attaches a PKCS#11 driver by hand or by registry [A-plan, A-reg]; Okular and LibreOffice reach them through
Mozilla's store [O-help]. **Cloud**: the consortium's interface sends a digest, never the document, and the person confirms with the
provider [C-api]. **Qualified signatures**: only the EU's service computes the word, from the lists [D-doc]. Ours does too.

## 4. Making

| step | common way | goes wrong |
|---|---|---|
| start | Acrobat: *All tools*, *Use a certificate*, *Digitally sign*, draw a box [A-sign]. PDF-XChange: *Protect*, *Sign Document* [X-sign]. LibreOffice: *File*, *Digital Signatures*, opens in Draw [L-help] | *Fill & Sign* stands nearer and is another thing |
| identity | a list; a new one is made in the same dialogue [A-sign, X-sign] | Acrobat's page recommends 1024 bits *for stronger encryption* over 2048 [A-self]: the wrong way round |
| appearance | text, name, picture, saved under a name [A-look, X-opts] | |
| certify | Foxit: *Permitted Actions* in the dialogue, Pro only [F-certify] | |
| lock | Acrobat: a box in the dialogue [A-sign] | the only signer can clear it; with several, ask for the original [A-limits] |
| time stamp | a server set up once; Foxit then asks *Allow* or *Block* at each signing [F-time] | without one the time is the computer's |
| long-term | *Include signature's revocation status*, or added later by the menu [A-verify, F-ltv] | nobody says until when |
| many documents | PDF Studio [Q-batch], Autofirma [V-auto], EU service [D-demo]. Not in Acrobat's pages read | |
| signing something that runs | Acrobat warns where the document has actions embedded, and offers to go on [A-warn] | |

**A picture is not a signature.** Preview's *Sign* places a drawn picture [Y-preview]. Foxit's Quick PDF Sign makes what its manual calls *self-signed
signatures (ink signatures)* [F-quick]: two things in one phrase, and the page makes only the second. What people misunderstand: that a picture proves who
signed; that a real signature is the box on the page; that a printed copy still has it. Papers has the clearest pair of names: *Add Visual Signature* and *Sign Digitally…* [P-view].

## 5. Privacy

| what is sent | who does it | asked? |
|---|---|---|
| a question about one certificate to its issuer (OCSP), which tells the issuer which certificate, when, and from where | Acrobat, Foxit, Nitro | not found that anybody asks. Acrobat first looks in the document and in its cache [A-revkey] |
| the load of a list | Acrobat, Power PDF | Acrobat asks before installing [A-update] |
| a digest to a time stamp server | all that sign | Foxit asks [F-time] |
| the whole document | the EU demonstration; it says so before the upload [D-demo] | said |
| nothing | Poppler's own, Okular's bar was not measured; ours until the person allows it | ours names each address and asks |

## 6. Published attacks

| attack | what it does | who fell | answers | ours |
|---|---|---|---|---|
| forgery, incremental saving, wrapping (2018) [K-2018] | breaks or goes round the check | nearly every program tried | fixed, one by one | the digest and the range are checked, gaps are said (`notes.rs:1817`). **Incremental saving: judged valid with a false sentence** (F1) |
| shadow attacks (2020) [K-shadow, K-ndss] | hidden content is put in before signing and shown afterwards | 16 of 29, Acrobat and Foxit among them [K-ndss] | lists of permitted changes; the authors broke several | changes are counted by kind; the unnamed kind is said, and does not touch the word |
| certified documents (2021) [K-cert] | a comment or a signature box, both permitted, covers text | 15 of 26 for comments, 8 for signatures [K-press] | Adobe, Foxit, LibreOffice patched [K-press, A-apsb] | *permitted* and *locally valid*, nothing about the covering |
| a name typed by the signer | trust in the company's root makes any name good | not in the papers | Firefox names the certificate (seen-M) | **we show the typed name** (F2) |

## 7. Case by case: what ours says

*Trusted* means: started with our test root named and unknown revocation accepted. Without a named root nothing is ever called valid.

| case | the best of the others | ours | code | missing |
|---|---|---|---|---|
| when judged | at opening | after the first page, never in its way | ADR 1044 | |
| where shown | bar, panel, mark | the status line, cut off | `native_window.rs:2698`, GTK `window.rs:58` | bar, panel, strip: 10900, 10903, 11102 |
| one good | green line | *locally valid* among some ten sentences | `notes.rs:4101` | 10900, 10902 |
| broken digest | red | *not called valid here … modified after it was signed* | `verdict.rs:658` | the panel |
| issuer unknown | yellow | *no certification path … reaches any anchor supplied* | `verdict.rs:382` | plain words: 10902 |
| expired | with its date | refused, *at the instant asked about* | `notes.rs:4348` | the date: 10913 |
| revoked | red | refused | `verdict.rs:700` | 10912 |
| no revocation answer | passes, as we read Acrobat's switch | withheld; a switch accepts it | `policy.rs:3077` | a click that asks: 10912 |
| old algorithm | EU service | refused by the dated table | `notes.rs`, `verdict.rs:382` | 10913 |
| time stamp | Acrobat's words | judged; the document's own stamp also refused as a person's signature (F3) | `notes.rs:1641` | 10914 |
| partly signed, gaps | *invalid* | each said | `notes.rs:1817-1880` | 10915 |
| text replaced later | LibreOffice warns, Foxit lists | *has not changed since it was signed* (F1) | `notes.rs:4109` | 10905, 11102 to 11104 |
| certified, forbidden change | LibreOffice warns | refused, with the clause: right | `notes.rs:2853` | |
| certified, permitted change | *partially signed* | valid; kinds counted | `notes.rs:2853-2938` | 10907 |
| several signatures | the worst one's line | one report after another, no summary | `notes.rs:1011` | 10901 |
| see what was signed | Foxit: one click; Okular: in the properties | Shift+O, read-only tab: good | `signed_revision.rs` | the click, the changes: 10906, 11102 |
| a drawn frame, no signature | nobody | silence | round 3464, files 50 to 52 | 11107 |
| who signed | the certificate's name | the typed name (F2) | `notes.rs:1912` | 10908 |
| signature taken out | nobody | said | seen-Q on file 18 | 10915 |
| EU-qualified | EU service | said, from the lists | `notes.rs:4246` | the panel |
| trust: own roots | settings page | a switch on the command line | `policy.rs:3052` | 10909, 10910 |
| trust: company | registry, plist, served file | the same switch | `policy.rs:3190` | 10911 |
| what is sent | not asked | nothing, until asked and allowed: **the best found** | `revocation_fetch.rs:118` | the click |
| making one | all | nothing; a signature field does not answer a click | `form.rs:119`, `fields.rs:1060` | 10917 to 10925 |
| picture of a signature | all | none | | 10925 |
| report to keep | EU service | the terminal's text | `dispatch.rs:1349` | 10916 |
