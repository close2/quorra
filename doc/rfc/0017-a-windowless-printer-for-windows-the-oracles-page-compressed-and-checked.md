# RFC 0017 — A windowless printer for Windows: the oracle's page in native XPS, rasterised only where XPS cannot hold it, and checked before it is sent

Status: **accepted** (the owner's `doc/questions/A1762` answered section 9's six questions; the
route of section 3.8 is revised by it; Q1835 asks two questions of the XPS writer).

**Summary.** A library and an executable, `quorra-print.exe`, print a PDF on Windows with no
window. Every job is **native XPS** written from the print display list the windows already draw
(ADR 4339): paths, glyph runs over fonts rebuilt from the oracle's outlines, images, gradients,
opacity and opacity masks, sent through the Print Document Package API (section 3.3). Section 3.5
maps ISO 32000-2's imaging model onto ECMA-388 construct by construct: what maps exactly, what maps
by a stated construction, and what XPS cannot hold, which `render-cpu` draws as an image **for that
element, that region or that page only**, named in the job's report. The PNG-band raster of every
page is a fallback the reader asks for (`--raster`), and a 512 MB `--max-spool` guards the two
places a spool can still multiply. Four checks hold what is printed to the screen's reading
(ADR 4340), and check 3 now reads the XPS package back on Linux and Windows' own output in CI.

Round: 2504, commissioned by the owner on 2026-12-03.
Companions:
- RFC 0004, print and preview. Its print intent, Route B and DPI policy are what this RFC carries
  to Windows.
- RFC 0009 §2.7–2.8, the spool and IPP submission.
- RFC 0010, the Windows host and the C ABI.
- RFC 0011, XFA's layout.

Decisions taken with it: ADRs 4337 to 4340, on what a printed page holds and how that is proven.

**Registers.** This RFC uses three kinds of evidence:
- Bug trackers, forums and Microsoft's documentation say how print *systems* behave: spool sizes,
  which API takes what.
- The measurements in section 2 are this VM's, made with the installed Ghostscript 10.05.1 and
  poppler 25.03.0.
- What a printed page *shows* is the specification's alone (principle 5). Nothing here takes
  another renderer's output as a target.

## 0. The constraint that comes first: what is printed is correct

The owner, 2026-12-03, verbatim: "very important: we have had one viewer (an older pdfium) which
just omitted text of input fields. something like this should never happen. be extra careful that
what we print is correct. you will probably need ADRs for how to handle annotations..."

**The defect is on record.** The other reports below have the same shape.

- **pdfium issue 932**, "Filled forms are printed blank" (<https://bugs.chromium.org/p/pdfium/issues/detail?id=932>,
  read through its mirror <https://groups.google.com/g/pdfium-bugs/c/2YH7j6o45VU>). Opened 2017-11-07,
  closed WontFix 2020-09-24. The reporter traced it to a render call that passed `false` for
  widget annotations, so the page was drawn without its fields. Flattening first did not help a
  second user. A maintainer could not reproduce it on Chrome 85.
- **Mozilla bug 1715476** (<https://bugzilla.mozilla.org/show_bug.cgi?id=1715476>, pdf.js, 2021).
  An unmodified field's value was missing from the printed page. It was closed as a duplicate of
  bug 1773680.
- **KDE bug 343834** (<https://bugs.kde.org/show_bug.cgi?id=343834>, Okular). Choice fields' values
  are missing from print. It was still confirmed in 2025.

Each of the three is a printed page reached by a second, weaker path than the screen's. A windowless
printer is the case where nobody would notice, because there is no screen to compare with. So the
four ADRs come before any route:

| ADR | rule |
|---|---|
| 4337 | Table 167's flags read for print. Normal appearance. An annotation with no appearance is constructed, or **named with page and object number**. Named losses go through the reader's four levels, and **a silent job refuses by default**. |
| 4338 | A field prints its **current** value, unsaved edits included. A stored `/V` whose appearance shows no text is **repaired from `/V` and the repair is named**. A construction that loses characters is a loss. A dynamic XFA form is a loss until RFC 0011's layout exists. |
| 4339 | **One interpretation.** The library asks `viewer_core`'s `Query::PrintPage` under `Purpose::Print`, exactly as the windows do. Table 147's print entries are a silent job's defaults. The XPS writer writes that display list, and `render-cpu` draws only its fallbacks and `--raster` (ADR 4421). No transport adds a mark. |
| 4340 | **Four checks.** (1) Every field value reaches the print display list, checked before spooling on every job. (2) Clause-derived fixtures, pdfium 932's shape among them. (3) Each route's bytes are decoded and compared with the oracle. For XPS: the package read back on Linux, and "Microsoft Print to PDF"'s output in CI (ADR 4428). (4) A corpus walk whose unnamed-loss figure must be zero. |

What is built today, from a census of the tree:
- `Purpose::Print` and `Query::PrintPage` go through the screen's `open::interpret`.
- `annotation::displayed` applies Table 167.
- Construction covers the standard subtypes. Stamp, Caret, Redact, PrinterMark, TrapNet, 3D and
  Watermark without `/AP` are refused with a reason.
- Fields are drawn from `ViewState` values. `variable_text::Owed` names every shortfall.

What is owed:
- page and object numbers in the loss sentences;
- ADR 4338 point 3's repair;
- ADR 4340's four checks. **No test today prints a page holding a typed field value**, so check
  1 and its fixtures come first in section 6;
- possibly the display list's per-annotation provenance, which check 1 needs. Phase 1 measures
  whether the list already carries it.

## 1. Motivation

The owner, 2026-12-03, verbatim: "I want a tool (probably both a library and an exe) which allows
printing of PDFs in Windows. Acrobat Reader doesn't allow this without opening a window and
ghostscript sometimes blows up PDFs to huge print jobs, which regularly abort (please search the
internet, it might be a known problem and you can find example documents which blow up. if not,
tell me and I will try to get one). afaik this tool will only be interesting for windows, as all
other is accept PDFs in their printing systems. evaluate if it would make sense to also try to
replace existing code in those printing systems (like being a new cups driver...)"

And, the same day: "if possible let the tool allow both direct printing without any interaction or
with printer selection first".

Windows has no PDF in its print system. An application renders, and GDI or XPS carries the result.
Everything that prints a PDF on Windows without a window has to bring a renderer, and the bytes
that renderer hands the spooler are the job.

## 2. The blow-up, measured

### 2.1 It is a known problem, with a known mechanism

| source | route | what it says |
|---|---|---|
| Ghostscript bug 690595 <https://bugs.ghostscript.com/show_bug.cgi?id=690595> | `mswinpr2` | Spools of gigabytes from PDFs of a few megabytes. The device renders each page at the printer's resolution and depth, and GDI spools the bitmap uncompressed. Artifex's answer is a lower `-r`. |
| Microsoft KB 919543 <https://learn.microsoft.com/en-us/troubleshoot/windows-server/printing/large-emf-spool-file-size-print-document-lots-raster-data> | any GDI raster | GDI does not compress raster in the EMF spool, and doubling the DPI quadruples it. It cites a 1 MB PDF producing a 500 MB EMF. Workaround: "Print directly to the printer". |
| Ghostscript bug 693016 <https://bugs.ghostscript.com/show_bug.cgi?id=693016> | `ps2write`, `pdftops` | Cairo-made pages declare a whole-page transparency group, so every page is rendered to an image. `ps2write`'s default is 720 dpi, giving 15–185 MB from 1.85 MB. |
| Ghostscript bug 707523 <https://bugs.ghostscript.com/show_bug.cgi?id=707523> | `ps2write -r600` after CUPS `pdftopdf` | Transparency forces rasterising: 39 s against 4 s with transparency off. Ken Sharp: PostScript has no transparency model, so an image is the only correct route. |
| Red Hat bug 142253 <https://bugzilla.redhat.com/show_bug.cgi?id=142253> | Ghostscript to PostScript | 2.2 MB became 108 MB, and a 2 MB datasheet became 105 MB. WONTFIX, 2006. |
| Ghostscript bug 690133 <https://bugs.ghostscript.com/show_bug.cgi?id=690133> | a 1200 dpi raster device | A one-page photo PDF filled the disk with temporary files. |
| poppler issue 344 <https://gitlab.freedesktop.org/poppler/poppler/-/issues/344> | `pdftops` | Any transparency rasterises the *whole* page. |
| Adobe forum <https://community.adobe.com/t5/acrobat-reader-discussions/pdf-file-1-39mb-91-pages-spools-to-huge-size-when-trying-to-print/td-p/10744139> | a printer driver | 1.39 MB and 91 pages spooled to about 399 MB. |
| Adobe forum <https://community.adobe.com/t5/acrobat-reader-discussions/pdf-files-size-increasing-in-printer-spooler/td-p/11710492> | a printer driver | 100–400 KB spooled to 16–28 MB. Adobe's reply blames transparency flattening for printer languages without transparency. |
| SumatraPDF documentation <https://www.sumatrapdfreader.org/docs/Printing> | page image through GDI | Says the spool "can be large". A user reports 1 GB by page 3 of a 13-page scan. |

**The mechanism has three causes, and they multiply.** First, a printer language with no
transparency (PostScript, PCL, GDI's own model) forces a raster of the page, and often of the
whole page. Second, the raster is made at the device's full resolution. Third, GDI spools it
uncompressed. The owner's aborting jobs are the product.

### 2.2 Samples

These were found and kept under `~/scratch/print-samples/` only. `SOURCES.md` there lists each one.
**None states a licence**, so none is committed and each is linked from here.

| sample | URL | reported |
|---|---|---|
| `ausgabe1-evince.pdf`, 1.85 MB, 46 pages | <https://bugs.ghostscript.com/attachment.cgi?id=8557> (bug 693016) | Whole-page transparency groups: 15–185 MB of PostScript. |
| `eog-1200dpi.pdf`, 5.78 MB, 1 page | <https://bugs.ghostscript.com/attachment.cgi?id=4539> (bug 690133) | Temporary files fill the disk at 1200 dpi. It is also in the tika corpus. |
| `price.pdf`, 430 KB, 4 pages (inside a gzipped tar) | <https://bugs.ghostscript.com/attachment.cgi?id=25292> (bug 707523) | Transparency rasterised, 10× slower. |
| `SampleTransparent.pdf`, 86 KB, 1 page | <https://sourceforge.net/projects/cupsdriverkodak/files/SampleTransparent.pdf/download> | Transparent image over text, through the CUPS raster path. |

No public sample was found for the gigabyte GDI spools of bug 690595, the KB and the Adobe threads.
Their reporters attached none. **Section 2.3 reproduces that route's size by arithmetic, so the owner's
sample is wanted as a confirmation, not as the evidence.** `doc/questions/Q1762` question 6 asks for
one of the documents that actually aborted.

### 2.3 The bytes each route would send

Each figure is megabytes for the whole document. They come from
`/home/quorra/scratch/agent/r2504/measure/measure.sh` and `bands.py`, run on 2026-12-03. The
corpus rows are tika-corpus files and the Ghent Output Suite V5.0's test pages. The columns:
- *pdfwrite*: PDF rewritten, the vector baseline.
- *ps2write*, *pdftops*: PostScript, Ghostscript's and poppler's.
- *xpswrite*: Ghostscript's XPS.
- *pxlcolor/pxlmono 600*: PCL XL at 600 dpi.
- *DIB 300/600*: a 24-bit uncompressed bitmap per page, rows padded to four bytes. This is
  `mswinpr2`'s spool, computed from the page sizes.
- *GDI bands*: the same at 300 dpi, sent in 64-row bands with all-white bands skipped and grey
  bands at 8 bits. This is the best an uncompressed GDI route can do.
- *PCLm* and *PWG*: compressed raster, Flate strips and PackBits rows.
- *zlib bands*: 24-bit 300 dpi bands, zlib level 6. This is the size of a PNG-band route.

The commands, so that the table can be made again without the scripts:
- every Ghostscript column is `gs -q -dSAFER -dBATCH -dNOPAUSE -sDEVICE=<device> [-r<dpi>] -o <out>
  <file>`, with `pdfwrite`, `ps2write` and `xpswrite` at their default resolutions, and `pxlcolor`,
  `pxlmono`, `pclm` and `pwgraster` at the column's resolution;
- *pdftops* is `pdftops -level3 <file> <out>`;
- the DIB columns sum `ceil(3w/4)·4·h` over `pdfinfo`'s page sizes at the column's resolution;
- *GDI bands* and *zlib bands* read `gs -sDEVICE=ppmraw -r300 -o -` in bands of 64 rows.

The rasters here are Ghostscript's. They stand in for this tree's raster of the same page at the
same size, which is what matters to a byte count.

| sample | pages | input | pdfwrite | ps2write | pdftops | xpswrite | pxlcolor 600 | pxlmono 600 | DIB 300 | DIB 600 | GDI bands 300 | PCLm 300 | PWG 300 | PWG 600 | zlib bands 300 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| ausgabe1-evince | 46 | 1.9 | 1.6 | 182.3 | 23.6 | 14.8 | 258.8 | 97.8 | 1200.6 | 4803.6 | 591.1 | 25.3 | 6.7 | 22.0 | 21.3 |
| SampleTransparent | 1 | 0.09 | 0.05 | 9.9 | 1.2 | 0.2 | 12.7 | 3.0 | 26.1 | 104.4 | 8.1 | 1.0 | 0.07 | 0.2 | 0.9 |
| price (707523) | 4 | 0.4 | 0.2 | 5.5 | 3.0 | 7.9 | 9.9 | 6.5 | 104.5 | 417.7 | 49.3 | 2.1 | 1.2 | 4.2 | 1.7 |
| eog (690133) | 1 | 5.8 | 0.1 | 16.1 | 15.6 | 41.8 | 77.8 | 15.0 | 26.1 | 104.4 | 23.3 | 7.1 | 0.2 | 0.6 | 6.8 |
| GWG ALL X4 | 6 | 15.5 | 10.6 | 39.4 | 11.8 | 1.0 | 95.2 | 13.6 | 147.1 | 588.6 | 118.4 | 5.0 | 1.4 | 4.1 | 4.5 |
| GWG CMYK X4 | 3 | 4.3 | 1.3 | 17.1 | 7.9 | 0.5 | 43.6 | 6.5 | 73.5 | 294.3 | 59.8 | 2.2 | 0.7 | 2.1 | 2.0 |
| GWG ICC-CMS X4 | 2 | 11.9 | 8.6 | 14.0 | 4.0 | 0.3 | 32.1 | 4.4 | 49.0 | 196.2 | 39.4 | 1.8 | 0.4 | 1.3 | 1.7 |
| GWG SPOT X4 | 1 | 3.0 | 0.8 | 8.6 | 3.0 | 0.2 | 19.6 | 2.7 | 24.5 | 98.1 | 19.2 | 1.0 | 0.3 | 0.7 | 0.9 |
| LIBRE_OFFICE-86155 | 4 | 1.3 | 0.5 | 28.1 | 4.6 | 0.8 | 191.2 | 7.1 | 104.4 | 417.5 | 75.4 | 2.1 | 0.4 | 1.1 | 1.7 |
| LIBRE_OFFICE-122447 | 13 | 1.2 | 1.2 | 13.5 | 2.7 | 28.0 | 18.8 | 10.4 | 339.3 | 1357.0 | 113.5 | 10.2 | 2.6 | 8.9 | 9.1 |
| REDHAT-1284092 | 4 | 1.1 | 0.5 | 24.0 | 2.8 | 0.5 | 33.8 | 8.4 | 101.0 | 403.9 | 32.8 | 2.9 | 0.2 | 0.7 | 2.5 |
| MOZILLA-1024766 | 6 | 1.1 | 0.7 | 3.2 | 0.6 | 0.6 | 22.6 | 1.6 | 16.7 | 66.9 | 16.0 | 0.4 | 0.1 | 0.3 | 0.3 |
| MOZILLA-549234 | 1 | 1.3 | 1.0 | 3.1 | 3.3 | 164.7 | 0.8 | 0.8 | 23.9 | 95.7 | 11.4 | 0.2 | 0.07 | 0.2 | 0.09 |
| PDFBOX-4690 | 25 | 1.2 | 1.1 | 3.8 | 4.7 | 35.6 | 26.9 | 26.5 | 449.8 | 1798.9 | 140.8 | 6.2 | 4.3 | 14.0 | 4.5 |
| poppler-88151 | 30 | 1.3 | 0.5 | 69.9 | 17.7 | 2.3 | 184.5 | 29.1 | 783.0 | 3132.4 | 428.6 | 7.0 | 4.9 | 14.7 | 6.2 |

One corpus file, `PDFBOX-3233-0.pdf`, is left out. Ghostscript drew its four pages white, so its
raster figures measure nothing.

What the table says:

- **The `mswinpr2` route is the gigabytes.** 46 pages of `ausgabe1-evince` are 1.2 GB at 300 dpi and
  4.8 GB at 600, about 2 500 times the file. Thirty pages of `poppler-88151` are 3.1 GB at 600.
  Skipping white bands and sending grey at 8 bits halves this at best (591 MB). **An uncompressed GDI
  raster is not a route, at any resolution a printer deserves.**
- **The PostScript and PCL XL routes are tens to hundreds of times the file.** `SampleTransparent` is
  ×110 through `ps2write`, and `LIBRE_OFFICE-86155` is ×147 through `pxlcolor`. Poppler's `pdftops`
  is consistently smaller than Ghostscript's `ps2write`, ×5–×12 against ×22–×110. This matches bug
  693016's 300 against 720 dpi.
- **A compressed raster of the whole page at 300 dpi is 1–13 times the file.** PWG at 300 dpi is the
  smallest raster in every row: 6.7 MB for 46 pages. A zlib (PNG) band route is 21 MB. These are the
  sizes of the oracle's page, *with nothing flattened by anybody else*. They are smaller than every
  PostScript and PCL XL route on every transparency sample.
- The vector XPS and PDF baselines are small when they work. Ghostscript's `xpswrite` blew up once
  (165 MB from 1.3 MB). That is Ghostscript's XPS writer and not XPS. Section 3.5 maps this tree's display list
  onto XPS and prices it against this table.

## 3. Windows print routes, priced

### 3.1 GDI, raster (`StartDoc`, `StretchDIBits` per band)

- **Coverage**: every queue, including every v3 driver.
- **Fidelity**: the oracle's raster, exactly.
- **Spool size**: the *DIB* and *GDI bands* columns, unless the driver takes a compressed image.
  `StretchDIBits` accepts `BI_PNG` and `BI_JPEG` when the driver says so. Microsoft's page: "applications must call the CHECKJPEGFORMAT or CHECKPNGFORMAT escape to verify that the printer recognizes the JPEG or PNG image", and a driver that cannot takes the call as a failure
  (<https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-stretchdibits>). With PNG
  the spool is the *zlib bands* column. Without it, it is hundreds of megabytes.
- **Price**: the `unsafe` Win32 surface (section 4.4), and a spool-size prediction that has to be
  made before spooling (section 4.2's `--max-spool`).

### 3.2 GDI, vector (paths, text and images as EMF records)

- **Coverage**: every queue.
- **Fidelity**: it **cannot carry** this tree's imaging model. GDI has no blend modes, no soft
  masks and no shading types 4–7, and its alpha is `AlphaBlend` of bitmaps. Text needs installed
  fonts or becomes paths. Every page with transparency becomes vector plus raster islands, and the
  islands are uncompressed again.
- It is the route that makes a page differ from the oracle's, which ADR 4339 point 3 forbids as a
  default. **Not proposed.**

### 3.3 XPS through the Print Document Package API

- **Status**: `IPrintDocumentPackageTargetFactory::CreateDocumentPackageTargetForPrintJob`, Windows
  8 and later, carries no deprecation note
  (<https://learn.microsoft.com/en-us/windows/win32/api/documenttarget/nf-documenttarget-iprintdocumentpackagetargetfactory-createdocumentpackagetargetforprintjob>).
  The older XPS Print API is deprecated: "Client applications should use the Print Document Package
  API instead" (<https://learn.microsoft.com/en-us/windows/win32/printdocs/xpsprint-functions>).
- **How a package reaches it.** `IPrintDocumentPackageTarget::GetPackageTarget` gives an
  `IXpsDocumentPackageTarget`, whose `GetXpsOMPackageWriter` returns the writer that takes pages
  (`IXpsOMPackageWriter::AddPage`). `IXpsOMObjectFactory::CreatePackageFromStream` "[o]pens a stream
  that contains an XPS package, and returns an instantiated XPS document object tree"
  (<https://learn.microsoft.com/en-us/windows/win32/api/xpsobjectmodel/nf-xpsobjectmodel-ixpsomobjectfactory-createpackagefromstream>).
  So `print-job` writes the whole package as bytes, on any system, and `print-windows` loads those
  bytes into the object model and hands its pages to the package writer. **The package's bytes are
  the one artefact**: what check 3 reads on Linux is what Windows is given.
- **What it sends**: native XPS 1.0 (ECMA-388, first edition, June 2009,
  <https://ecma-international.org/publications-and-standards/standards/ecma-388/>): paths, glyph runs
  over embedded fonts, images, gradients, opacity and opacity masks, drawn from the print display
  list. Section 3.5 maps ISO 32000-2's imaging model onto it, construct by construct. What it cannot
  hold is drawn by this tree's raster **for that element, that region or that page only**, placed in
  the package as a PNG image and named in the job's report (section 3.8).
- **Coverage**: an XPS queue keeps the package. That means a v4 driver, an XPSDrv v3 driver and
  the Microsoft IPP Class Driver. Microsoft: in protected print mode "Driverless printing supports a limited number of PDLs based on public standards such as PWG Raster and PDF", with "Client-side rendering", and "Most print jobs in Windows today involve some XPS conversion"
  (<https://learn.microsoft.com/en-us/windows/modern-print/windows-protected-print-mode/more-information-on-windows-protected-print-mode-for-enterprises-and-developers>).
  On a driverless queue the class driver renders our XPS to PWG Raster or PDF, which is a rendering
  of our vectors by Windows' XPS rasteriser and no longer the oracle's pixels (section 3.5's last
  paragraph prices that).
- **The v3 GDI queue.** The spooler converts XPS to GDI through its XPS-to-GDI conversion module,
  XGC (<https://learn.microsoft.com/en-us/windows-hardware/drivers/print/windows-print-path-overview>:
  "The two conversion options are: GDI-to-XPS conversion (MXDC). XPS-to-GDI conversion (XGC)").
  Microsoft says what XGC does with the constructs GDI lacks: it "tries to algebraically remove
  transparency (that is, alpha channel in colors and images and opacity and opacity mask on Canvas)
  in WPF graphics as much as possible, without using GDI raster operations and PostScript bitmasks"
  (<https://learn.microsoft.com/en-us/windows-hardware/drivers/print/high-fidelity-print-output>).
  Where it cannot, the region becomes a bitmap, and GDI spools a bitmap uncompressed (KB 919543,
  section 2.1). What that does to each construct is section 3.5's *v3* column. **The
  owner's machine measures it** (A1762 item 2); until then the job's report states, on a v3 queue,
  the area of every construct XGC is expected to flatten and the uncompressed size that area costs.
- **Third-party v3 and v4 drivers are leaving.** Microsoft's servicing plan: "July 1, 2026 Printer
  driver ranking order modified to always prefer Windows IPP inbox class driver", and "July 1, 2027
  Except for security-related fixes, third-party printer driver updates will no longer be allowed"
  (<https://learn.microsoft.com/en-us/windows-hardware/drivers/print/end-of-servicing-plan-for-third-party-printer-drivers-on-windows>).
  The queues that keep the package are the ones Windows is moving to.

### 3.4 Raw bytes past the driver (`StartDocPrinter` with `RAW`, `WritePrinter`)

- **What it is**: the bytes of a page description language we write go to the queue unchanged.
  That means PWG Raster, the spool PDF (`viewer_host::spool`) or PCLm-shaped raster.
- **Coverage is narrow, and Microsoft says so**: "V4 drivers are XPS-based drivers. RAW databases aren't compatible", "XPS_PASS has replaced RAW for v4 drivers"
  (<https://learn.microsoft.com/en-us/previous-versions/troubleshoot/windows/win32/v4-print-driver-raw-mode-pcl-postscript>,
  archived). On a v3 queue the spooler does not say which language the printer behind it speaks.
- **Not proposed as a default.** It stays on the map for one case: the reader names the language,
  `--route raw --pdl pwg`, for a queue they know.

### 3.5 ISO 32000-2's imaging model in XPS, construct by construct

PostScript and PCL XL have no transparency, so a transparent page in either becomes a raster
(bug 707523). **XPS has opacity, opacity masks and nested canvases, and it is the vector route
proposed.** It has one composition rule: ECMA-388 section 18.5 says "OpenXPS Document page markup
uses the painter's model with alpha channel", and a canvas with an opacity or a mask is composed on
"a temporary surface" whose "alpha channel [is set] to 0.0 (transparent)" and then drawn over its
container. That is §11's isolated group under the `Normal` blend mode and nothing else: there is no
blend mode, no knockout and no non-isolated group in ECMA-388.

**What the writer reads.** The print display list (`pdf_render::Command`), the one ADR 4339 point
1 names. It is not the document. By the time a page reaches it:
- a colour is straight RGBA in the oracle's RGB, already converted from its colour space (§8.6),
  through a separation's tint transform (§8.6.6.4) and with rendering intents applied;
- an image is decoded RGBA, with stencil, `/SMask` and colour-key masks folded into its alpha;
- glyphs are outlines (fill, stroke and clip, §9.3.6), and Type 3 glyphs are the commands their
  glyph procedures drew (§9.6.4);
- optional content and Table 167's flags have been decided for print.

So the writer maps one display list, and every construct below is a list construct. Three kinds:
- **exact**: XPS carries what the list says, and a consumer that follows ECMA-388 draws what the
  oracle draws, up to anti-aliasing at edges;
- **constructed**: a stated rewriting, argued in its ADR, whose output is the oracle's geometry
  and colour;
- **fallback**: drawn by `render-cpu` at the job's resolution and placed as a PNG image, for that
  element or region only, and named in the report.

The table states what the writer does (`print_job::xps`; review 2584 read it row by row). A
*region* is `Construct`'s name for the fallback, which the job's report gives beside it.

| list construct (ISO 32000-2) | XPS (ECMA-388) | kind | ADR | v3 queue (XGC) |
|---|---|---|---|---|
| fill, nonzero and even-odd (§8.5.3.3) | `<Path>` with `FillRule` NonZero/EvenOdd (section 11.2), `PolyBezierSegment` for cubics (section 19.49); a subpath that collapses under the job's pixels is the marks §10.7.4 paints, and no segment of no length is stated | exact; constructed where a subpath collapses | 4421, 4781, 4809 | GDI path, vector |
| clip (§8.5.4) and text clip (§9.3.6, modes 4–7) | `Clip` geometry on a `<Canvas>` per link of the clip chain (section 14.3), a run of nested rectangles one canvas | exact to depth 16 (section 18.2's nesting limit); deeper is the region `NestedTooDeep` | 4423, 4472 | GDI clip region, vector |
| stroke width, caps, joins, dashes (§8.4.3.2 to §8.4.3.6) | `StrokeThickness` in the effective space (section 19.39), caps Flat/Round/Square, `StrokeDashArray` and `StrokeDashOffset` divided by the width | exact; a dash array that draws no dash is `DegenerateDashes`, a dash past ±10¹² in thicknesses `PastTheLimits` | 4423, 4805 | GDI pen, vector |
| zero-width line (§8.4.3.2) | a pen one job pixel thick, the width the oracle strokes it at, bevelled; under an unequal stretch, the path's device image under a pen one unit thick (section 18.1.4 draws a stroke of width 0 as nothing) | constructed; a dashed one under an unequal stretch, or under no stretch, is region `ThinnestLine` | 4423, 4893 | vector |
| miter limit (§8.4.3.5) | ECMA-388 section 18.6.7.3 *clips* a miter at limit × half the thickness; §8.4.3.5 converts it to a bevel. `StrokeMiterLimit` = the PDF limit where no join exceeds it, `Bevel` where every join does; where both occur, the outline the oracle fills as one path under the non-zero rule: the stroker's bevelled outline and the kept mitres' triangles, the folding pieces of a curve that bends within the half-width, or a dashed stroke's dashes stroked by the oracle's dasher and stroker | exact for the first two; for the third the oracle's geometry, its curves flattened by the consumer; a dash of no length, a pattern past the dash bound, a segment of no length or a sub-pixel width is region `MitreLimit` | 4423, 4810, 4894, 4966 | vector |
| stroke adjustment (§10.7.5) | — | region `StrokeAdjustment` | 4423 | — |
| solid colour (§8.6) | 8-bit sRGB `#AARRGGBB` (section 15.2), the oracle's RGBA quantised as `render-cpu` quantises it; under `--native-colour`, a marked `ICCBased` or `DeviceCMYK` colour nothing composes as `ContextColor` under its own profile, a page under its output intent naming the intent's profile in its `PrintTicket`; a glyph run's colour stays sRGB | exact to the oracle | 4426, 4625–4627, 4705, 4725 | GDI colour |
| image, any filter (§8.9) | `ImageBrush` over a PNG part (section 9.1.5.2) of the decoded samples, alpha included, the oracle's reduction where finer than the job; where asked, the document's own JPEG once the sandbox decoded it to the oracle's samples | exact up to the consumer's resampling | 4426, 4471, 4493 | bitmap; **uncompressed in the EMF** |
| image the oracle draws by pixel centres (§8.9.5.3 `/Interpolate false`, §10.7.4) | the pixels the oracle draws, at whole job pixels, under the image's square as a clip | constructed | 4470 | bitmap, uncompressed |
| image on the device's grid (§11.6.5.2) | — | region `DeviceGridImage` | 4425 | — |
| glyphs, fill in a solid colour (§9.3.6 mode 0) | `<Glyphs>` (section 12) over a font rebuilt from the oracle's outlines (section 9.1.7, obfuscated by section 9.1.7.3), `Indices` advances unrounded (section 12.1.3), `UnicodeString` from the text layer, at most 5 000 glyphs a run; a glyph the font cannot carry stays a path, counted by reason | constructed | 4422, 4477–4480, 4784, 4838 | `ExtTextOut` with the embedded font, or paths |
| glyphs, fill with a shading pattern | each glyph the `<Path>` its fill is, with the path's brush, beside a run that carries the text filled black at an opacity of 1/512, under half a level of any pixel (section 12.1 gives a run with no `Fill` "no visible effect", and Microsoft Print to PDF drops one) | constructed | 4877, 4898 | vector |
| glyphs, fill with a tiling pattern | the glyph's `<Path>` filled with a tiled `VisualBrush` of the cell (sections 13.3, 13.4) beside a run that carries the text; a tile under two device pixels, or a record the list does not hold, keeps the tiles as commands | constructed, read back within `PLACED_BOUND`; the tiles exact, by recursion | 4837, 4981–4983, 5046 | as their contents |
| glyphs, stroke and fill-and-stroke (modes 1, 2, 5, 6) | the stroke a `<Path>` pen over the run's fill | constructed | 4422 | vector |
| Type 3 glyphs (§9.6.4) | the commands the glyph procedure drew, as elements; a glyph of one fill is a glyph of a run | exact, by recursion | 4422, 4570 | as their contents |
| axial shading (§8.7.4.5.3) | `LinearGradientBrush` (section 13.5), `SpreadMethod` Pad, the ramp re-stopped to at most 100 stops (section 18.2) within a quarter level a channel; an end `/Extend` does not extend is a transparent stop at its offset | constructed; region `GradientStops` where 100 stops cannot meet the bound | 4509, 4840 | XGC's gradient, **may be banded into bitmaps** |
| radial shading (§8.7.4.5.4) | `RadialGradientBrush` (section 13.6). Section 18.3.3's ellipses start at radius 0 at `GradientOrigin`, so a family whose circles nest is extended back to its apex, with transparent stops below its first circle | constructed; a cone, or equal radii, is region `Shading` | 4509, 4840 | as axial |
| function-based shading (§8.7.4.5.2) | — | region `Shading` | 4701, 4847 | bitmap |
| meshes (§8.7.4.5.5–8) | a `VisualBrush` whose canvas is aliased (section 10.2) of triangles, each a linear gradient brush where its colours vary along one direction, patches tessellated at the job's pixels as the oracle tessellates them, a three-coloured triangle as bands within a quarter level, every side stated by the same points in both triangles that share it, and a corner of one triangle on another's side a point of that side; within Table 18–1's 1 000 000 elements a page, the page's largest meshes its regions where together they pass it | constructed; region `Shading` past the page's count or where the alpha varies | 4702–4704, 4845, 4846, 4848, 4878, 4967, 5047 | vector or bitmap |
| a shading as a stroke's paint, or with `/Background` or `/AntiAlias` | — | region `Shading` | 4424, 4509 | bitmap |
| tiling patterns (§8.7.3) | where a job asks for path brushes (`Options::tiled_paths_as_brushes`, off by default: ADRs 5062, 5093), a path's fill the path filled with a tiled `VisualBrush` of the cell, a stroke the `<Path>` its solid stroke would be with the brush in `Path.Stroke` (section 11.1.3), a stroke of mixed mitres a canvas whose `OpacityMask` is its outline over a cover the brush fills (section 13.8), from the interpretation's record, in process or confined; by default, and for a stroke whose circles are elements of their own, a tile under two device pixels or a record the list does not hold, the cells the interpreter replayed, as commands | constructed, read back within `PLACED_BOUND`; the cells exact, by recursion | 4421, 5031, 5045, 5046, 5093, 5095 | as their contents |
| constant alpha `CA`, `ca` (§11.6.4.4) | `Opacity` (section 14.1) on the element | exact | 4425 | **flattened algebraically or into bitmaps** |
| isolated, non-knockout group, `Normal` (§11.4.5) | `<Canvas>` with `Opacity` (section 18.5 rule 6), written even at 1 | exact; a clipped group whose alpha is shape with an element outside its clip is region `AlphaIsShapeClipped` | 4425, 4450, 4469 | as constant alpha |
| non-isolated group (§11.4.5) | the same `<Canvas Opacity>` as an isolated group: every element is `Normal` once classified, and §11.4.4's backdrop removal and re-compositing cancel | exact | 4425, 4895 | as constant alpha |
| alpha soft mask (§11.6.5.1, `/S /Alpha`) without `/TR` | `OpacityMask` with a `VisualBrush` of the mask's commands (sections 13.8, 14.5): "the per-pixel opacity ... is determined by the alpha channel" | exact | 4425 | bitmap mask |
| luminosity soft mask, or any mask with `/TR` (§11.6.5.1) | `OpacityMask` with an `ImageBrush` of the oracle's mask values at the job's pixels, alpha `255 − v` under one opaque black rectangle drawn on the white page, its unit square placed on the device rectangle and from there into the list's space (sections 13.4.1, 13.8) | within one level at the job's resolution: the stored alpha is within half a level of the oracle's mask, so a channel is within half a level before each side rounds; at a finer resolution, only within a job pixel of the mask's own edges | 4425, 4927 | bitmap mask |
| blend modes other than `Normal`/`Compatible` (§11.3.5) | — (section 18.5 has none) | region `BlendMode`, with its backdrop | 4425 | — |
| knockout groups (§11.4.6) | — | region `Knockout`; a knockout shape outside one is drawn as its object | 4425 | — |
| a group with its own blending colour space (`/CS` not RGB, §11.3.4 and §11.6.6) | — | region `BlendingSpace`; a page's own blending space is the whole page | 4425 | — |
| overprint (§11.7.4), carried as the list's `Overprint` mode | — | region `Overprint`; a page whose list overprints is the whole page | 4425 | — |
| transfer functions (§10.5), applied by the oracle after compositing | one affine map per channel over every mark, each opaque under `Normal` with no mask — a solid colour, an image's samples, an axial or radial ramp, or a group of alpha one of these — the paper white under the map or covered at every job pixel: each colour, sample and stop taken through the map (any other map differs at anti-aliased edges by up to its whole range); a mesh, a function shading, a mark under a mask or an alpha keeps the page | constructed, within the tables' half level; otherwise the whole page (`TransferFunction`) | 4426, 4897, 4965, 5094 | as the marks |
| spot colours (§8.6.6.4–5) | the alternate the oracle drew, in sRGB | exact to the oracle; the plate is not sent | 4426 | GDI colour |
| separations and press conversion (§8.6.6.4, §14.11.5) | — | the whole page (`Separation`) | 4426 | — |
| coordinates past ±10¹², a geometry past 100 000 points (section 18.2) | — | region `PastTheLimits`; a page past 1 000 000 elements without its meshes is the whole page | 4805, 4878 | — |
| annotations' appearance streams (§12.5.5) | their commands, as the interpretation draws them with Table 167's print flag decided | as their contents | 4421 | as their contents |
| halftones (§10.6) | not sent; the device screens (section 8) | inapplicable, as before | — | — |

**A fallback region is the oracle's pixels of that region at that point in the painting order.**
A blend mode reads the backdrop, so the region's image is `render-cpu`'s raster of every command up
to and including the construct, over its bounding box at the job's resolution; consecutive such
commands share one region. It is placed opaque, and the commands after it are written as vectors
over it. A page whose regions cover more than half its area, a page whose markup passes Table 18–1's
1 000 000 elements once its largest meshes are regions, or a page whose list carries a state the
oracle applies to everything it composites (a transfer function, a blending space, a separation,
overprint) is written as one raster of the page (ADRs 4427, 4878).

**What "exact" costs where a consumer is not the oracle.** On an XPS queue the printer or the
class driver rasterises our markup, so anti-aliased edges, image resampling and gradient dithering
are Windows' and the printer's. ADR 4339 point 3 required a vector route to equal the oracle page
by page; ADR 4421 replaces that with check 3's two halves (ADR 4428): the package read back by this
tree equals the oracle at every exact construct, byte for byte, and within a stated bound at every
constructed one; and Windows' own rendering, read back from "Microsoft Print to PDF", equals it
within `raster-compare`'s tolerance and holds every field value (check 1 again, on the output).

**Prices against section 2.3.**
- *Spool.* The package is written before it is sent, so its size is a count, not a prediction.
  Markup for paths and glyph runs is of the order of the content streams it came from: the
  *pdfwrite* column is the floor. Images are the decoded samples as PNG, capped at the job's
  resolution, so an image never costs more than the *zlib bands* figure of its own area. Fallback
  regions cost the *zlib bands* figure of their area. **The bound is the *pdfwrite* column plus the
  *zlib bands* figure of the image and fallback area**: for `ausgabe1-evince`, whose pages are
  whole-page transparency groups in `Normal` mode (bug 693016) and therefore a canvas each, about the
  *pdfwrite* 1.6 MB plus its images, against 21 MB of bands and 1.2 GB through `mswinpr2`. Phase 2
  measures it on every sample in section 2.2 with `print-job --dry-run --report`.
- *A JPEG grows.* An image the document stores as `DCTDecode` is sent as PNG of its decoded samples,
  three to ten times its JPEG size, because no byte of the document crosses into `print-windows` or
  Windows' decoders (ADR 4426; Q1835 asks whether the owner wants the bytes passed through).
- *Fidelity.* Exact constructs are the oracle's geometry and colour. Constructed ones are within
  the bound their ADR states. Fallback regions are the oracle's pixels.
- *A v3 queue.* XGC flattens constant alpha, groups and masks where it cannot remove them
  algebraically, and GDI's `GradientFill` has only rectangles and triangles, so a gradient may be
  banded or become a bitmap. Each becomes an uncompressed bitmap of its area at the
  printer's resolution. The report states that area and its uncompressed size on every v3 job, and
  the job is refused when it passes `--max-spool` (section 3.8).

### 3.6 Past the Windows queue: IPP straight to the printer

`viewer_host::print_submission` already submits over IPP with the `ipp` crate. An IPP Everywhere
printer must take PWG Raster and should take PDF (<https://pwg.org/ipp/everywhere.html>). Sending
the oracle's PWG Raster to the printer's own URI gives the *PWG* column, the smallest raster in the
table, and no driver touches it.
- **Price**: the job never appears in Windows' queue, a print server is bypassed, and a printer
  without IPP is unreachable.
- It is **an option** (`--route ipp --uri ipp://…`), not the default.

### 3.7 The PDF itself to the printer (RFC 0004's Route A)

The printer's interpreter draws the page. That printer's reading of a page is what RFC 0004 §3
declined, and ADR 4339 point 3 declines it here too. **Not proposed.**

### 3.8 The proposal

**Every job is a native XPS package written from the print display list (section 3.5), sent through
the Print Document Package API. What XPS cannot hold is the oracle's raster of that element, that
region or that page, and the report names each one.** The owner, A1762: "I would prefer no
rasterization but using the XPS API "correctly". the proposed pipeline would only be a fallback, or
if the user explicitly asked for rasterizing."

| queue or request | transport | spool, `ausgabe1-evince` |
|---|---|---|
| any queue the Print Document Package API reaches (v4, XPSDrv, IPP Class Driver, and v3 through XGC) | native XPS, fallback regions as PNG images in it | the vector floor plus images; phase 2 counts it |
| a v3 queue whose XGC flattening is predicted past `--max-spool` | refused before sending, with the area to blame and the `--raster` alternative's size | — |
| `--raster` (the reader asks for it), every page | XPS package of PNG bands at the printer's resolution, clamped to RFC 0004's 150–600 dpi | ≈ 21 MB at 300 dpi |
| `--raster --route gdi`, a v3 queue with `CHECKPNGFORMAT` true | `StretchDIBits` with `BI_PNG` bands | ≈ 21 MB |
| `--raster --route gdi`, a v3 queue without PNG | uncompressed bands, white skipped, grey at 8 bits, **checked against `--max-spool` before anything is sent** | 591 MB against the budget |
| `--route ipp` | PWG Raster to the printer's URI | ≈ 6.7 MB |
| `--route raw --pdl pwg/pdf` | the reader's named language through `WritePrinter` | 6.7 MB, or the spool PDF |

The budget is the owner's "regularly abort", turned into a rule, and it now guards the two places
where a spool can still be multiplied: XGC's flattening on a v3 queue, and the raster route without
PNG. A job whose spool, counted or predicted, passes `--max-spool` (default 512 MB, A1762 item 1)
is not started. It is reported with the figure and with the alternative that fits.

**Never a silent loss.** Every fallback is a line of the report: the page, the region in points,
the construct that forced it (one of section 3.5's fallback rows by name) and the pixels it cost.
A fallback is not a loss of content, because the oracle drew it, so it does not go through ADR
4337's levels; a job asked for `--no-fallback` refuses instead of drawing one (exit status 5).

## 4. The library and the executable

### 4.1 Crates

- **`print-job`**: platform-neutral, `#![forbid(unsafe_code)]`. It does the following:
  - opens a document as `viewer_core` does (ADR 4339);
  - plans the sheets from `viewer_host::printing` (placement, n-up, Table 147's defaults);
  - collects the losses (ADRs 4337, 4338) and runs check 1 (ADR 4340);
  - writes each sheet's display list as an XPS fixed page (section 3.5): a `<Canvas>` tree of
    paths, glyph runs, image brushes, gradient brushes and opacity, with the clip side table as
    `Clip` geometry;
  - rebuilds each font the page's glyphs came from as an unhinted CFF-flavoured OpenType font of
    the outlines the oracle drew, subset to the glyphs used and obfuscated (ECMA-388 section
    9.1.7.3, ADR 4422);
  - draws each fallback region with `render-cpu` and places it as a PNG image (ADR 4427);
  - writes the package: OPC parts in a ZIP container, deflated through the workspace's `flate2`,
    with the content types, relationships and `FixedDocumentSequence` ECMA-388 section 9.1
    requires, and a PrintTicket part (section 9.1.9) carrying copies, duplex and paper;
  - reads such a package back into a display list (`xps::read`, only what the writer writes), so
    check 3 runs on Linux (ADR 4428);
  - for `--raster`: renders each sheet in bands with `render-cpu` and encodes PNG bands (the
    workspace's `png`) and PWG Raster (PWG 5102.4: a header and PackBits-style rows,
    hand-written);
  - holds the spool PDF, which stays in `viewer_host::spool`.

  Everything here is testable on Linux. **No PDF byte crosses into `print-windows`**: fonts are
  rebuilt from outlines and images are re-encoded from samples, so Windows' font and image parsers,
  which run outside this tree's confinement, see only bytes this tree wrote.
- **`print-windows`**: the one crate with `unsafe`. Its calls are winspool (`EnumPrinters`,
  `GetDefaultPrinter`, `GetPrinterDriver`, `DocumentProperties`, `StartDocPrinter`/`WritePrinter`),
  GDI (`CreateDC`, `StartDoc`, `StretchDIBits`, `ExtEscape`), comdlg32 (`PrintDlgEx`), and the Print
  Document Package API's COM with the XPS object model (`CreatePackageFromStream`,
  `GetXpsOMPackageWriter`, `AddPage`), through Microsoft's `windows` crate. Every call there is an `unsafe fn`.
  - It follows `viewer-ffi`'s pattern: one `abi`-style module, an `unsafe_position` test that
    counts its tokens, and only rasters, sizes and settings in its signature.
  - On non-Windows targets it compiles to a stub, so the workspace builds and lints everywhere.
- **`quorra-print`**: the executable, in `print-windows`'s `src/bin/`. It ships as its own
  `quorra-print.exe` beside `quorra.exe` in the release, under Apache-2.0 (A1762 item 4).
- **The C ABI**: `quorra_print_*` in `viewer-ffi`'s header and library, under `QUORRA_ABI_VERSION`.
  RFC 0010's .NET host then prints through the same code, and a C caller links one DLL. It keeps
  ADR 0247's shape:
  - one function per setting;
  - an owned job handle;
  - losses read as an owned batch (`quorra_print_losses`, `_count`, `_at`, `_free`);
  - no callbacks;
  - progress by polling `quorra_print_job_progress`.

  The sequence is:
  1. `quorra_print_job_open(path_utf8, password_utf8)`;
  2. `quorra_print_job_set_printer`, `_copies`, `_duplex`, `_pages`, `_paper`, `_scaling`,
     `_tray`, `_dpi`, `_route`, `_max_spool` and `_restrictions`;
  3. `quorra_print_job_choose_printer` for the dialog mode;
  4. `quorra_print_job_run`, which returns a status code equal to the CLI's exit status;
  5. `quorra_print_job_free`.

  As built (ADRs 4585, 4586): the job is `print_windows::job::PrintJob`, and its module reads the
  document under `#![forbid(unsafe_code)]`; `quorra_print_job_open` takes the document's bytes
  rather than a path, each step writes the exit status through an `exit_status` out-parameter,
  `_at` is three accessors (`_kind`, `_page`, `_sentence`), the batch's C type is
  `quorra_print_loss_batch`, `_max_spool` takes bytes (ADR 4709), and `_route`, `_scaling` and
  `_tray` wait for phase 3.

### 4.2 The command line

`quorra-print [options] FILE.pdf…`, with no window, ever, except the system's dialog under `--choose`.

| option | meaning |
|---|---|
| `--printer NAME` / default printer | `GetDefaultPrinter` when absent |
| `--choose` | the dialog mode, section 4.3 |
| `--copies N`, `--collate` | `DEVMODE`'s `dmCopies`/`dmCollate` (Table 147 `NumCopies` when absent) |
| `--duplex none/long/short` | `dmDuplex` (Table 147 `Duplex`) |
| `--pages 1-3,7` | (Table 147 `PrintPageRange`) |
| `--paper A4/Letter/…/auto` | `dmPaperSize`, lying as the queue's `dmOrientation` has it (ADR 9669); `auto` is `viewer_host::printing::paper_for_page` |
| `--tray NAME/auto` | `dmDefaultSource`; `auto` is Table 147 `PickTrayByPDFSize` |
| `--scale fit/actual/shrink`, `--n-up 1/2/4` | `viewer_host::printing::Scaling`, `PagesPerSheet` (Table 147 `PrintScaling`) |
| `--dpi N` | the resolution of fallback regions and of `--raster`; otherwise the printer's, clamped 150–600 |
| `--raster` | every page as the oracle's raster, section 3.8; the reader's explicit request |
| `--no-fallback` | refuse (status 5) rather than draw any region as a raster, naming each |
| `--route auto/xps/gdi/ipp/raw` and `--uri`, `--pdl` | section 3.8; `auto` is native XPS |
| `--max-spool SIZE` | section 3.8 |
| `--restrictions LIST` | ADR 6637's list: a bare `off/warn/ask/on` for every operation and for ADR 4337's losses, or `operation:level` pairs — `print` and `print-quality` are Table 22 bits 3 and 12 — and `losses:level`, this tool's key alone (ADR 7045); with no level for losses a silent job refuses one, and `ask` refuses without `--choose` |
| `--password-stdin` | §7.6's user password, never on the command line |
| `--report json/text` | the job's report on standard output: printer, route, DPI, pages, predicted and sent bytes, every loss and repair by name, and every fallback region with its page, rectangle, construct and cost; `json` is one object a document, ADR 4711's schema |
| `--dry-run OUT` | writes the transport's bytes to a file instead of a queue (ADR 4340 check 3 reads it) |

Exit statuses:

| status | meaning |
|---|---|
| 0 | spooled, with no loss |
| 1 | spooled, with warned losses |
| 2 | usage |
| 3 | the document cannot be opened, or the password is wrong |
| 4 | refused by a restriction |
| 5 | refused for losses, each named |
| 6 | the predicted spool passes `--max-spool`; on the native XPS route, the package as written (ADR 4709) |
| 7 | the printer was not found, or refused the job |
| 8 | the dialog was cancelled |

"Spooled" means the spooler took the job. `--wait` polls the job (`GetJob`) until it has printed
or failed, and maps the result onto statuses 0 and 7.

### 4.3 The two modes the owner asked for

- **Silent.** No window and no question. The printer is named or the default, and the settings
  come from options, else from Table 147, else from the queue's `DEVMODE`. A loss cannot be asked
  about, so the reader's level decides it, and `ask` refuses (ADR 4337 point 5). **Price**:
  nothing beyond section 4.1.
- **Printer selection first (`--choose`).** The system's own print dialog, **`PrintDlgEx`**, and
  then the silent path with what it returned. The dialog returns `DEVMODE`, `DEVNAMES`, page ranges
  and copies (<https://learn.microsoft.com/en-us/windows/win32/api/commdlg/ns-commdlg-printdlgexa>).
  - Its owner "must be a valid window handle; it cannot be NULL". So the executable creates one
    top-level window that is never shown, and it owns nothing but the dialog. The only thing on
    the screen is the system's dialog. This is the one place a Windows API forces a window, and
    the window has no content.
  - `PD_USEDEVMODECOPIESANDCOLLATE` is set so that the driver does copies. The page says
    otherwise "you must ignore the value of nCopies".
  - Losses found before the dialog are shown in the job's report. At `ask` they become a system
    `TaskDialog` question after the dialog. That is a second system window, still not ours.
  - **Price**: comdlg32 and user32 calls in `print-windows`, about a day of work. It carries
    `PrintDlgEx`'s own look, which is the Windows 7-era dialog.
- **Rejected for now**: `IPrintManagerInterop::ShowPrintUIForWindowAsync`, the modern dialog. It
  needs an `HWND` too
  (<https://learn.microsoft.com/en-us/windows/win32/api/printmanagerinterop/nf-printmanagerinterop-iprintmanagerinterop-showprintuiforwindowasync>).
  It drives a WinRT `PrintTask` that asks the application for *preview pages*. That is correct work
  for the WinUI window (RFC 0010), where a preview already exists, and wasted work in a tool
  without a window. `PrintDlg`, which takes a `NULL` owner, is older still and has nothing more to
  offer.

### 4.4 Confinement on Windows

The project's sandbox is seccomp-BPF and Landlock, and on Windows `pdf-sandbox` installs nothing
today (`doc/todo/35`). The library therefore has what `quorra.exe` has:
- decoders in the worker process;
- the request deadline;
- `MAX_PIXELS`;
- interpretation in-process.

**That is a stated loss, and the executable's report states it on every run**, as `quorra` does.

What Windows offers is known:
- a job object for the memory ceiling (`JOB_OBJECT_LIMIT_PROCESS_MEMORY`);
- AppContainer with no capabilities, which gives no file system and no network;
- a restricted token;
- `PROCESS_MITIGATION_SYSTEM_CALL_DISABLE_POLICY`'s `DisallowWin32kSystemCalls`
  (<https://learn.microsoft.com/windows/win32/api/winnt/ns-winnt-process_mitigation_system_call_disable_policy>).

**The printer's shape suits it better than the viewer's.** The renderer needs no GDI and no window.
It reads the document, draws bands and hands back pixels. Only the broker needs win32k and the
spooler. So a confined `print-job` worker can have win32k disabled, which a windowed renderer
cannot. This is phase 4. The `unsafe` process creation lives in `print-windows`, never in a crate
that reads PDF bytes. Principle 3's rule, "Untrusted input never reaches unsafe code", holds: the
broker's `unsafe` sees pixels and settings only.

### 4.5 Building and testing here

| what | where |
|---|---|
| `print-job`, its XPS writer and reader, its encoders, ADR 4340 checks 1, 2 and 4, check 3's read-back half for XPS, PWG, PNG and spool PDF | this VM, every round |
| `print-windows` compiled and linted | this VM: `--target x86_64-pc-windows-gnu` with the installed mingw (`x86_64-w64-mingw32-gcc`), and `x86_64-pc-windows-msvc` is installed for `cargo check` |
| running it | **no Wine on this VM** (`which wine` finds nothing, and none is installed). CI's `windows-latest` (already used for the WinUI host) has the built-in "Microsoft Print to PDF" queue. A job printed there is a PDF this tree can read back, which is check 3's Windows half with no printer (ADR 4428 says what it verifies). |
| the C ABI from .NET | `dotnet` SDK 10.0.404 at `/usr/share/dotnet` builds `Quorra.Interop` here. Running it is CI's. |
| real queues: v3 PCL/PostScript, v4, IPP Class Driver, and what XGC does with each section 3.5 construct | the owner's Windows machine (A1762 item 2) |

## 5. Other systems: should quorra become a CUPS filter?

**What they do today, with the evidence:**
- **CUPS 2.x / cups-filters 2.x** (Apache-2.0, <https://github.com/OpenPrinting/cups-filters>):
  - PDF is the job format. `pdftopdf` (libqpdf) does copies and n-up.
  - Raster is made by Ghostscript (`gstoraster`, AGPL or commercial,
    <https://ghostscript.com/licensing>) or by poppler (`pdftoraster`).
  - PostScript comes from `pdftops`, whose renderer is selectable: `gs` by default, or `pdftops`,
    `pdftocairo`, `mupdf`, or `hybrid` per printer make.
  - The README itself names transparency, especially Cairo's, as what goes wrong.
- **CUPS 3.x**: all-IPP, driverless only, no external filters (cups-filters README). Drivers become
  PAPPL printer applications (Apache-2.0, <https://github.com/michaelrsweet/pappl>).
- **IPP Everywhere**: PWG Raster required, PDF recommended. The client renders.
- **macOS**: `cgpdftoraster` in the CUPS chain, CoreGraphics by its name. It is not replaceable
  (evidence is thin, a CUPS list post of 2012).
- **Android / Mopria**: the app hands the framework a PDF (`PrintDocumentAdapter`). AOSP's built-in
  print service carries MuPDF and PWG and PCLm writers, by its file names. Mopria printers take
  PCLm, PWG Raster or PDF.

**Verdict.**
- **No CUPS driver now.** The owner's premise holds. On every system but Windows a PDF goes into the
  print system and something else renders it. The direction is client-side rendering to PWG Raster
  or PDF (CUPS 3, IPP Everywhere, Windows' own protected print mode).
- There is no filter slot left to take in CUPS 3, and the filter slot in CUPS 2 is being retired.
- **The cheap, real thing is a by-product.** Phase 1 writes PWG Raster from the oracle anyway, so a
  `quorra-pdftoraster` CUPS 2 filter (PDF in, CUPS/PWG raster out, a standalone executable) is a
  small wrapper. A PAPPL printer application that accepts PDF and drives an IPP Everywhere printer
  with our raster is a medium one.
- Either would replace Ghostscript and poppler only on the machines whose owners install it.
  OpenPrinting's renderer list grew by `mupdf` through GSoC proposals (2013, 2016, 2017), so
  adoption is possible and slow.
- The licence fits: Apache-2.0 on both sides.
- **The viewers on Linux already do the better thing**: `viewer_host::print_submission` sends the
  oracle's spool over IPP. Q1762 question 3 asks whether the owner wants the filter.

## 6. Phases

| phase | what | where it runs |
|---|---|---|
| **1** | ADR 4340 checks 1 and 2, the loss sentences with page and object, ADR 4338 point 3's repair (round 2506, built). Left: a button's state in check 1, `PrintPage::fields` across `viewer-confined`; ADR 4337's silent-job refusal is built (ADR 4512) | this VM |
| **2** | **the XPS writer.** A `print-job` crate that writes a package from the print display list by section 3.5's table, rebuilt fonts included; the report's fallback lines; `xps::read` and check 3's read-back half; `--dry-run` and `--raster` on Linux. Then `print-windows`' silent mode over the Print Document Package API, and CI on `windows-latest` printing to "Microsoft Print to PDF" (check 3's Windows half) | this VM, then CI |
| 3 | `--choose` (`PrintDlgEx`), `--wait`, the GDI raster transport for `--raster --route gdi`, `--max-spool` against XGC on v3 queues, the C ABI and the .NET host's print through it. Built: `--choose` (ADRs 4541, 4974), `--wait` (ADR 4543), the C ABI (ADRs 4585, 4973, 4997), the GDI raster transport (ADRs 5053, 5054) and the budget against XGC's predicted flattening (ADR 5055). The C ABI's `_route` (ADR 5082). Left: XGC measured on a real v3 queue | CI, and the owner's machine for v3 |
| 4 | a confined `print-job` worker: job object, AppContainer, win32k off. `doc/todo/35`'s Windows half. The default on Windows (ADR 5199): the worker and its broker (ADRs 5077, 5080), the job object (ADR 5078), win32k refused from creation (ADR 5157), the AppContainer (ADR 5159), the install's grant (ADR 5197) and a restricted token made one with the container's (ADR 5221), the dialog the broker's (ADR 5238), and the C ABI's job held in the worker and driven a step at a time (ADR 5254). Its tests run on Windows (ADR 5253) | Windows |
| 5 | constructions the phase 2 census finds worth taking from the fallback rows (for example a mesh bound, or a knockout group whose elements do not overlap), each its own ADR | this VM |

**No CUPS work** (A1762 item 3). Section 5's by-products are asked again after phase 1.

**Phase 2's first round, brief-sized.**
- **Slot**: the `print-job` crate and its XPS writer for the exact rows of section 3.5 (paths,
  clips, strokes, solid colour, images, constant alpha, isolated `Normal` groups, alpha masks), with
  glyphs as paths (shared `PathGeometry` resources, ADR 4422 point 4); every other row a fallback
  region named in the report. `xps::read` for the same subset, and check 3's read-back half over
  ADR 4340's fixtures and section 2.2's samples, with each sample's package size and fallback area
  written into the record.
- **Out of the slot**: rebuilt fonts and glyph runs, gradients, the constructed rows, every
  Windows call.
- **Gates**: the fast gates of `print-job` and its dependencies; the conformance suite.
- **Budget**: one round; the next takes rebuilt fonts, the one after gradients and luminosity masks.

## 7. Difficulty

- **Easy**: the interpretation, the placement, the spool and the IPP submission already exist. PNG
  is a dependency the workspace has, and so is `flate2` for the ZIP container. Check 1 reads what
  selection reads. The exact rows of section 3.5 are a walk of a tree the list already is.
- **Medium**: the package's OPC parts and its PrintTicket, `DEVMODE` and the driver's quirks, the
  fallback regions' bounding boxes in painting order, and the constructed rows (miter joins,
  gradient re-stopping, the radial cone).
- **Hard**: rebuilding a font from outlines: a CFF `CharStrings` INDEX of the oracle's cubic
  outlines, `hmtx` from the advances the list placed, and a `cmap` only where the text layer gives
  one Unicode per glyph. And what XGC does on a v3 queue, which only the owner's machine measures.
- **Hard, and the project's standing debt**: Windows confinement. There are no safe wrappers to
  reuse. The `winprint` crate exists (BSD-3-Clause, 0.2.x) and uses `unsafe` internally, which is
  evidence of the API surface and not a dependency to take.

## 8. Specification contact

- §12.5.3 Table 167: ADR 4337.
- §12.5.5: ADR 4337 point 3.
- §12.7.4.3 and Table 224's `NeedAppearances`: ADR 4338.
- Table 231: ADR 4338 point 4.
- §12.2 Table 147's print entries: ADR 4339 point 2.
- §8.11.4.5: ADR 4339 point 1.
- §12.5.6.22: ADR 4339 point 1.
- §7.6.4.2 Table 22 bits 3 and 12: section 4.2.
- §10.6.1: halftones stay inapplicable, because the job carries contone colour to a device that
  screens it (RFC 0004 §4).
- Table 29's `NeedsRendering`: ADR 4338 point 6.
- §8.4.3, §8.5.3, §8.5.4, §8.6, §8.7.3, §8.7.4.5, §8.9, §9.3.6, §9.6.4, §10.5, §11.3.4, §11.3.5,
  §11.4.4–§11.4.6, §11.6.4.4, §11.6.5 and §11.7.4: section 3.5's table, read against the list
  constructs that carry them, ADRs 4421 to 4426. They decide what the XPS writer must reproduce,
  and the rows are the ones `render-cpu` already implements; the writer changes none of them.

The four rows ADR 4340 re-reads are phase 1's ledger work. This round changed no row.

## 9. The owner's answers (`doc/questions/A1762`) and what is still asked (`doc/questions/Q1835`)

1. **The route.** "I would prefer no rasterization but using the XPS API "correctly". the proposed
   pipeline would only be a fallback, or if the user explicitly asked for rasterizing." Sections
   3.3, 3.5 and 3.8, ADRs 4421 to 4428.
2. **A Windows machine.** The owner will try to provide one; "Microsoft Print to PDF" is suitable.
   Check 3's Windows half runs in CI meanwhile (ADR 4428).
3. **CUPS.** None now; revisit after phase 1.
4. **Licence and distribution.** Apache-2.0, `quorra-print.exe` beside `quorra.exe`.
5. **A stale appearance.** Print the appearance and name the mismatch, ADR 4338 as written.
6. **A sample.** None for now; the owner will share one if found.

Q1835 asks two things the XPS writer's ADRs leave to the owner: whether a colour the document
states in CMYK, an ICC space or a spot ink is sent in that space (ECMA-388 section 15.1) rather
than as the oracle's sRGB, and whether a JPEG's bytes may pass to Windows' decoder unchanged.
