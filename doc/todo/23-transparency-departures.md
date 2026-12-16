# Transparency departures

Status: each reported where it can change a pixel. **§11.5.3's population is closed** — its device
branch is taken (ADR 0217) and both residues (ADR 0220), and a blend mode inside a `DeviceCMYK`
mask group is composited in the group's four components, with §11.3.4's complement, rather than on
one weighted channel (ADR 1342) — **§11.4.6's shape is closed** (ADR 0234), and **§11.4.4's
non-isolated group is drawn** (ADR 0237). The standing population was priced (ADR 0251) and built
in two halves: the four components as two rasters (ADR 0262), and the conversion into the blending
space as a right inverse of the ink cube, which closed the standing item (ADR 0263). **The press is
the document's** (ADR 0272), which closed the largest condition the web has.
**No backend row is left on this file**: `render-raster` draws §11.4.4's non-isolated group
(ADR 0274), §11.4.7's two rasters are drawn through quorra (ADR 0275), and `render-raster` states
§11.4.6's two stages since quorra lifted both refusals at `2c9bdd0`, the four corpus pages once
refused for it agreeing with the CPU oracle (ADR 0291) — so what remains is the interpreter's.
**The flag that says a group changed the page's blending space is scoped to the page the way the
space itself is** (ADR 0276): 77 of the standing row's 85 were a soft mask, an isolated group
inside an `/SMask`'s group having taken the whole page off §11.4.7's ink route.
**§11.3.5.3's row is closed with no code written for it** (ADR 0277): the rule that clause gives the
black component is what its own four functions return on the neutral colour the black raster
holds, so a backend that implements §11.3.5.3 for three components implements it for four, and the
refusal it fired from is deleted rather than narrowed.
**A knockout group whose rule can change no pixel is §11.4.4's group, and NOTE 6 makes a
non-isolated group nested in an isolated knockout group §11.4.5's** (ADR 0307):
`knockout_blend_multiply.pdf` draws the colour §11.3.5.2 states rather than one two channels away,
which all three references draw, and `knockout_inner_backdrop.pdf` reports no departure it does not
have. **This file's last two constructions are built** (ADR 0327): §11.4.6's non-isolated knockout
group is drawn on the oracle with the initial backdrop retained beside the accumulation, and an
isolated group that *introduces* a sampleable four-component space composites in it as §11.4.7's
pair one scope down — `Command::Group` carries the space and the second element list.
`issue18032.pdf` **agrees with the CPU oracle** (its `/AIS` blocker, a page-wide flag a `Q`-restored
statement two forms away had set, is scoped to the group), and `bug1721218_reduced.pdf` is drawn in
ink and is in `AMBIGUOUS_PAGE_DRAWN_IN_INK` with its own reading — nearer to `poppler` than any two
references sit to each other. Both are refused by name on `render-gpu` and `render-raster` and the
frames go to the oracle, which is a backend row only in the sense ADR 0327 prices: a scene under
composition cannot resolve a pair per pixel or retain a backdrop beside a layer.
**§11.6.4.3's `/AIS` is honoured** (ADR 0415): under `/AIS true` §11.3.7.2's three opacity inputs
are all 1.0 — §11.6.4.2 gives the object's, this clause and §11.6.4.4 give the other two away — so
the alpha a rasteriser already draws an element with *is* its shape, and the shape half of
`Command::Shaped` is the element itself. No vocabulary, no backend arm, no raster: `/AIS true` is
the one reading under which one number per pixel cannot disagree with the shape. Corpus: 0 pages,
measured over every page of the nine documents that state the entry. Web: 1 of 65 944,
`6573550.pdf`, whose knockout group draws.
Priority: 23
Corpus: 0 documents
Clauses: §11.3.5.3, §11.3.7.2, §11.4.4, §11.4.6, §11.5.3, §11.6.4.3, §11.6.4.4, §11.6.6, §11.7.5.3,
§8.6.5.5, §8.6.5.6, §8.6.5.7, §11.7.2, §14.11.5
Code: `crates/pdf-model/src/content/transparency.rs` and `transparency/`, `crates/pdf-colour/src/colour.rs`,
`crates/pdf-render/src/blending.rs`, `crates/pdf-render/src/display_list.rs`,
`crates/render-cpu/src/groups.rs`, `crates/render-cpu/src/soft_mask.rs`

| | corpus | web witnesses | what it is |
|---|---|---|---|
| ~~a non-separable blend mode on such a page (§11.3.5.3)~~ | ~~1~~ → 0 | ~~1 of 1896, 2 of 4000, 27, 28, 31~~ → **0** | **closed, ADR 0277: the K rule is the clause's own four functions on a neutral pair, which is what the black raster is.** No display-list member, no backend arm, no refusal — and the explicit route it replaced (a `Backdrop` blend function, which is Destination-Over exactly) would have cost the quorra backend all 31 |
| a group inside the page composites in a different space (§11.6.6) — **the standing item now** | 0 | 78, 85 → **8 of 65 944** | 77 of the 85 were a mask's group counted as the page's (ADR 0276). A further **30** — 1 in the corpus, `bug1721218_reduced.pdf` — were a group that *introduces* a space on a page that states none, and **that shape is drawn** where the space is four components this tree can sample (ADR 0327): the corpus witness composites in ink. What the condition still fires on is a space the group-scoped pair cannot carry — a three- or one-component group inside a four-component parent (a per-pixel conversion between two presses) and four components no profile backs — each still reported by name where it composites. §11.7.5.3's black generation is off this list (ADR 1069) and its second bullet is carried out (ADR 1242). **Narrowed by §11.7.2** (ADR 0797): a device-space group of the same count inside a CIE-based one *is* that space and changes nothing, so a `/DeviceCMYK` group inside a profile's press and a `/DeviceRGB` one inside an sRGB page left this condition |
| an `/ExtGState` states `/BG`, `/BG2`, `/UCR` or `/UCR2` (§11.7.5.3) | 0 | 1 of 1896, 0 of 4000, 7 → **9 of 65 944** | **carried out** at the paint over every `DeviceCMYK` press, the output intent's included (ADR 2549); all nine state it at `soft_mask_depth` 0 |
| a page group whose components are not four this tree can sample | 0 | 14 of 4000, 106 → **5 of 65 944** | what is left after ADR 0272: a `/DeviceGray` or `Lab` page group, or four components with no profile behind them, so §11.3.4 has no formula to apply and no conversion out. **`/DeviceGray` is off this row** (ADR 0790): one component is three equal channels, drawn by one interpretation under `Compositing::Grey`. **`CalGray` and a one-component profile are off it** (ADR 0792): the component is composited and a sampled curve out rides on the display list. **`CalRGB` and a bi-directional three-component profile never sat on this row and are drawn** (ADR 0797). What stays is `Lab`, which the clause forbids, a one-component space the clause does not list (`Separation`, `Indexed`), a profile whose curve has no inverse and a three-component table profile with no `B2A` — reported on every mark or where something composites, and the population of that is a number the corpus gate prints. **The table profile is drawn where it has a `B2A`, §11.5.3's mask branch with it, and three former silences are reports** (ADR 0851); **so is the last shape §11.5.3 had left — a four-component profile as a *mask* group's `/CS`, which is §11.4.7's pair of rasters inside the mask** (ADRs 0856, 0857), so what is reported of a four-component space is a profile §11.3.4 rules out or a budget rather than a construction nobody had built. *What the two condition rows still fire on* below says, clause by clause, which of what is left is a debt and which is this reader telling the truth about a file |
| ~~the document names the press its `DeviceCMYK` is~~ | ~~0~~ | ~~151~~ → **0** | **closed, ADR 0272: the press is a value, and `CMYK_CORNERS` is one of them** |
| ~~a conversion *into* the blending space~~ | ~~5~~ → 0 | ~~61~~ → 0 | **closed, ADR 0263: a right inverse of the ink cube** |
| ~~the four components themselves~~ | — | — | **closed, ADR 0262: two rasters, no new format** |
| ~~a non-isolated group NOTE 5 cannot flatten~~ | ~~6~~ → ~~3~~ → ~~1~~ → 0 | | **the non-knockout ones closed**, ADR 0237; **two of the three knockout ones closed, ADR 0307** — one was §11.4.4's group wearing `/K`, the other was §11.4.5's wearing `/I false` under NOTE 6 — and **the last, `issue18032.pdf`, closed, ADR 0327**: the initial backdrop is retained beside the accumulation on the oracle, per element, which is exactly the construction ADR 0307 priced |
| ~~a soft-mask group with such a space~~ | ~~7~~ → 0 | | **closed**, ADRs 0217 and 0220 |
| ~~a luminosity mask's default `/BC` where an output intent stands in for the group's device `/CS` (§11.6.5.1 Table 142)~~ | 0 | not counted | **closed, ADR 1764**: `backdrop_values` defaults to `ColourSpace::initial_colour_of` of the `/CS` the group states, so a `/DeviceCMYK` group under a four-component intent is backed by §8.6.8's `[0 0 0 1]`; a group attributes dictionary draws on no resource dictionary, so no `/Default` space reaches it. No page of the six corpus arms moved |
| ~~a knockout element whose shape is not its coverage~~ | ~~5~~ → 0 | | **closed**, ADR 0234 |

Each remaining one is refused *by name* rather than approximated, and the name says **which** of
the conditions fired (ADR 0262). No corpus document is on this file: each that was is drawn, the
last two (`bug1721218_reduced`, `issue18032`) by the oracle (ADR 0327). `issue18032.pdf` keeps the
two reports §11.4.4 and §11.4.6 give it on the backends that cannot draw them.

## What the two condition rows still fire on, and how much of it is a debt

ADR 0850 says, for each of them, whether it should stay
reported or become drawn, **derived from the clause rather than from what would be nice**. They are two
different kinds of thing:

| what fires | the clause | so |
|---|---|---|
| `Lab` as a blending or mask group space | §11.3.4: it "shall not be used as blending colour spaces because the compositing computations in such spaces do not give meaningful results when applied separately to each component" | **stays reported, for good.** A file stating one is outside what the clause admits; drawing it would be inventing an arithmetic the standard says has no meaning |
| a one-component space §11.3.4 does not list — `Separation`, `Indexed` | §11.6.6's restrictions "exclude `Lab` and lightness-chromaticity `ICCBased` colour spaces, as well as the special colour spaces `Pattern`, `Separation`, and `DeviceN`" | **stays reported, for good.** Same shape: the file is what departs |
| a profile with no way in — no `B2A` this crate reads, or a curve with no inverse | §11.3.4: "the ICC profile shall be capable of both device to PCS and PCS to device transformations" | **stays reported, for good.** §11.6.5.1 makes the `/CS` "the colour space in which the compositing computation is to be performed" and there is nothing to convert the group's marks into |
| ~~a four-component profile as a *mask* group's `/CS`~~ | §11.5.3's colorimetric branch, §11.4.7's per-component compositing | **paid** (ADRs 0856, 0857). It was the one row of the six that named a construction rather than a condition the file fails, and the construction was buildable: the mask group is the pair of rasters and the `Y` is the press's own over four axes. What is left on the row is the *budget* — a page that has already named `colour::MAX_PRESSES` distinct presses — which is a bound rather than a debt |
| ~~a space the group-scoped pair cannot carry — a three- or one-component group inside a four-component parent, or two different spaces nested~~ | §11.6.6 puts a conversion at the `Do` | **paid** (ADR 1056): the group's conversion out is composed with the parent's conversion in (`transparency::composed_into_parent`) and the backend resolves the composition as it resolved the group's own; every pairing of the spaces this tree draws is built, a press inside a press and a group inside a mask's group included. **And the last of it is paid** (ADR 1103): `knockout_construction` applies its chosen rewrite to the black half beside the chromatic one and commits neither unless the results still pair, so the isolated knockout group naming four components is drawn too and nothing of this row is left |
| ~~four components no profile backs~~ | §11.6.6's own restrictions | **not a debt** (ADR 1230): a `/DeviceCMYK` group with no profile behind it composites in ADR 0263's assumed inks, and a four-component `/CS` that is neither `DeviceCMYK` nor a four-channel `ICCBased` space is one §11.6.6 excludes from being a group colour space at all, so the report is the clause carried out. What is left on these rows is `colour::MAX_PRESSES`, a resource bound rather than a reading |
| ~~§11.7.5.3's black generation~~ | §10.4.2.1's fork | **paid** (ADR 1069), and by reading rather than building: the functions parameterise §10.4.2.4, which §10.4.2.1 ranks below the branch this tree converts on, so the refusal bought nothing the fallback did not also fail to buy. The page keeps §11.4.7's space and the departure is named (`Unsupported::BlackGeneration`). The reading is this file's "§11.7.5.3 does not name §10.4.2.4" below |

**Four of the seven are not owed work at all** and the other three are paid, and that is worth saying plainly because a
`reported` row reads like a debt whether or not it is one: each of the first three names a
condition the *document* fails, and the report is this reader telling the truth about a file
rather than an admission about itself. The rows above keep them because a report with no
population is still a report, and because trap 5's rule is that unsupported input stays loud —
not because there is a construction waiting to be built.

## The K rule was the RGB rule, evaluated where the K is

**§11.3.5.3 gives the black component of a subtractive blending space a rule of its own** — "[f]or
the K component, the result shall be the K component of Cb for the Hue , Saturation , and Color
blend modes; it shall be the K component of Cs for the Luminosity blend mode" — and this file, the
ledger and the interpreter all called it a blend function neither raster has. **It is not a blend
function at all** (ADR 0277).

The clause's auxiliary functions "operate on colours that are assumed to have red, green, and blue
components", which is three, which is what each raster holds. The chromatic raster holds the
complements the clause's *first* bullet asks for, so `Hue` there is already the clause. The black
raster is **neutral in all three of its channels**, and on a neutral pair `Sat` is 0, `SetSat(C, 0)`
takes the clause's own `else` arm, `SetLum` returns the neutral colour of the luminosity it is
given, and `Lum` of a neutral colour is its level — so `Hue`, `Saturation` and `Color` come to `Cb`
and `Luminosity` to `Cs`. Worst gap over 200 000 neutral pairs: **1.19 × 10⁻⁷**, one ulp, which is
the residue of `0.3 + 0.59 + 0.11` not being exactly 1 in binary floating point.

So the round deleted a refusal and added no vocabulary. The explicit alternative was written first
and withdrawn with its own arithmetic recorded: `B(Cb, Cs) = Cb` under §11.3.3 is Porter-Duff
**Destination-Over** exactly, `tiny-skia` and `peniko` both have that operator and
`raster_scene::Compose` does not — so stating the rule rather than deriving it would have cost the
quorra backend all 31 documents and bought no pixel.

**What is now load-bearing is that the black raster is neutral**, which `Half::Black` guarantees by
painting `Color::grey`. A future change that put anything else in its other two channels would
break §11.3.5.3 silently, which is why the identity has a test on both a CPU and a GPU backend
rather than a paragraph.

## The report was the mask's, and the flag was not scoped

**77 of the 85 web documents this file called §11.6.6's standing item, and all three of the
corpus's, were a group declared inside a soft mask** (ADR 0276). `build_soft_mask` clears the
blending space in force for a mask group's content — ADR 0220's finding, because §11.5.3 reduces
such a group to one luminosity and §10.4.2.3's conversion to it is linear in the components — and
`Interpreter::blending_changed`, added later for a different question, was outside that scope. So
every isolated group inside an `/SMask`'s group compared its space against `None` and counted as a
group *the page* composites in, which took the whole page off §11.4.7's ink route.

The instrument was one `eprintln!` at the place the flag is set, printing the two spaces and the
interpreter's `soft_mask_depth`, over the 85 documents and their 1320 changes. Not one document had
changes in both places. **What the 8 real ones state** is three shapes over 32 sites: an isolated
group with a three-component `/CS` inside a `/DeviceCMYK` page (20), an isolated `/DeviceCMYK` group
inside an isolated three-component one (10), and an isolated `/DeviceGray` group inside a
`/DeviceCMYK` page (2).

**What that row needs is now one construction rather than four.** A group on the page that
introduces a space of its own has to composite its elements in that space and convert once at its
`Do`, which is ADR 0262's pair of rasters one scope down: `Command::Group` would carry a blending
space and a second command list, and three backends would have to resolve the pair before
compositing the group onto its parent. Both halves of the conversion between two presses already
exist — `Press::blending_space` out and `colour::rgb_to_ink` in — so what is missing is the display
list's vocabulary and not the arithmetic. 8 web documents and 0 corpus ones is what it is worth.
**Built for the four-component shape** (ADR 0327):
`pdf_render::GroupBlending` is that vocabulary word for word, the oracle resolves the pair, and
the other two backends refuse it by name. What the row keeps is the *other* direction — a three-
or one-component group inside a four-component parent, whose conversion out lands in the parent's
ink per pixel, which is a conversion between two presses no sampled grid here expresses — plus
four components no profile backs. §11.7.5.3's stated black generation is not a third (ADR 1069), **and the conversion a
three-component group takes into a `DeviceCMYK` parent carries the pair in force at the `Do`** (ADR 1242): that cube is sampled in the interpreter, beside
the graphics state, and what reaches a backend is the sampled cube either way. **The one-component
group on a page compositing on the device is drawn** (ADR 0790, `Interpreter::group_grey`): its result is grey in every channel and §10.4.2.2's conversion
out is the identity on that, so it composites onto its parent as any group does. The one-component
group *inside a press* is recorded whatever it holds — a one-component conversion changes an
opaque mark — so the pair falls back, the group is drawn grey on the device and the press is
reported; that is the shape a per-pixel
conversion between a grey and a press would close.

**54 of the 77 become complete and 23 keep a report they already had** — 21 of §11.4.4's
non-isolated group, one knockout, and three that join the non-separable row above. Web blending
reports over all 65 944: **157 over 156 documents → 83 over 82**.

## The press is the document's, and no ICC dependency was needed

**292 of the 65 703 web documents that open name a press**, and 286 of those name four components:
186 by a page group `/CS` that is a four-component `ICCBased` space (§11.7.2), 94 by §14.11.5's
output intent, 6 by §8.6.5.6's `/DefaultCMYK`. **Every one of those 286 profiles parses with the
`A2B` evaluator ADR 0009 wrote in this tree**, so the round that was set up as a dependency
question was a reading one. `crates/pdf-model/examples/press_census.rs` is the instrument.

Two clauses decide the direction. §8.6.5.5 requires the *file* to carry `B2A` for a blending-space
profile — and all 286 do — but places no requirement on the processor; §14.11.5's Table 401 names
`A2B` for this device outright: "the 'to CIE' (AToB) information may optionally be used to remap
source colour values to some other destination colour space, such as for screen preview or
hardcopy proofing". A screen is what this processor has. The conversion *into* the press is then
ADR 0263's right inverse of the same sampling, so a page has one colour model and no boundary.

**The residue this created is a number and it is the thing to watch.** A backend interpolates a
table, so a press is sampled onto a grid of seventeen per axis; over the 286 profiles that grid
departs from evaluating the profile by a median 5.99 and at most 14.52 of 255. No feasible side
reaches half a level — a v2 CMYK profile puts a steep sampled curve on each ink *before* its own
table, and sampling in linear light is worse rather than better. What closes it is per-axis input
curves beside the grid, which is what an ICC `A2B` tag is, and which the backend would have to be
taught. Against it stands the 48 to 51 of 255 that compositing in *somebody else's* four components
costs (ADR 0251), which is what the round removed.

## The four components were two rasters, and that is closed

**§11.3.4 applies the compositing formula per component** — "[t]he i th component of the result
colour 𝐶𝑟 shall be obtained by applying the compositing formula to the i th components of the
constituent colours" — so a rasteriser with three channels composites four by drawing the page
twice with a different three loaded. `Compositing::Subtractive(Half)` is which three; both halves
carry §11.3.4's additive complements, so the blend functions see what that clause requires without
anything being complemented around them; `pdf_render::BlendingSpace` carries the conversion out as
the ink cube's sixteen corners and `blending::resolve` applies it where §11.4.7 does, before the
medium. **`render-raster` draws it** and `render-gpu` refuses
the list. `QUORRA_FEEDBACK.md` §17 asked whether two `Target::Readback` renders against one quorra
device were possible; they always were, they share their uploaded resources and cost the second
pass no geometry at all, and `89d7dd77` added the test that keeps it so. So the work was here, and
it is one private `render` used twice with `pdf_render::blending::resolve` between it and the
medium — the construction `render-cpu` already had. The three corpus pages
(`personwithdog.pdf`, `issue12798_page1_reduced.pdf`, `bug1365930.pdf`) agree with the CPU oracle
at 0.0288, 0.0093 and 0.0760 mean, and the 3.5% of the web §17 measured is what it is worth on real
files. `render-gpu`'s refusal has a test of its own
(`headless_gpu.rs::the_gpu_refuses_a_four_component_page`). ADR 0275.

**ADR 0251's "second raster format" is therefore withdrawn as a requirement.** It was a true
statement about arithmetic — the ink cube is affine on no face of the cube, 48 of 255 at worst —
attached to a wrong statement about what carrying four components costs.

## The one component was one channel, and what is left of it is a choice between two routes

**§11.3.4's one-component row was never a raster question either**, by the same sentence ADR
0262 read for four (ADR 0790): the
formula is per component, so a space of one component composites one number per pixel and three
equal channels are that number three times. §11.3.5.3 says it of the non-separable modes in so
many words — "[b]lending in gray colour spaces ( DeviceGray , CalGray and ICCBased gray) shall be
done by conversion to RGB, blending in RGB, and then converting back to gray" — and each of its
four functions returns a grey for two greys. `Compositing::Grey` converts every colour on the way
in and nothing converts out; a `/DeviceGray` page group is one interpretation under it and an
isolated `/DeviceGray` group on a device page one run of its content. ADR 0790.

**What is left of the row is one thing, and it is not a construction.**

- ~~**`CalGray` and `ICCBased` 'GRAY'.**~~ **Drawn** (ADR 0792). Their component reaches the device through §8.6.5.2's gamma or a profile's curve,
  so the space's own component is not the channel's and compositing in device grey is a
  different picture; what was built is exactly what this bullet priced — compositing in the
  space's component under `Compositing::Calibrated` and applying the curve per pixel at the end,
  `pdf_render::GreyCurve` and `resolve_grey`, the one-dimensional form of the four-component
  `BlendingSpace` and `resolve` — for the page and for an isolated group. The conversion *in*,
  which no clause states, is the curve's inverse on the greys (`colour::GreyRoute`), ADR 0263's
  right inverse one dimension down. `press_census` over all 145 archives names the crawl's
  population: three `ICCBased` 'GRAY' page groups (`1407449.pdf`, `2760152.pdf`,
  `6942624.pdf`, all `kTRC`), three `/DeviceGray` ones, and no `CalGray`; the three draw and
  agree with the references by eye. `mupdf` and `ghostscript` composite the fixture's half-alpha
  black over white in a `/Gamma 1` `CalGray` group to 188 and 187 of 255 against this tree's
  188, so the construction is the one the two references that honour the space use.
- **Which conversion *into* the grey.** This tree takes §10.4.2.2 and §10.4.2.3 — the route
  every `/Luminosity` mask has taken since ADR 0217 — and `mupdf` and `ghostscript` take
  §10.4.2.1's other one, sRGB's linear-light luminance re-encoded, which puts a pure red at 129
  of 255 where the classic weights put it at 77; `poppler` ignores the space. §10.4.2.1 makes
  §10.3 a *should* for an ICC-enabled processor and the classic algorithms a *may* for a
  less-capable one. **They are not one decision, although a mask and a blending space share a
  sentence of §11.6.6: a second sentence separates them** (ADR 0850). §11.5.3's device branch converts the composited colour to `DeviceGray` "with no
  compensation for gamma or other colour calibration", and §10.3's route *is* a colour
  calibration — so for a `/Luminosity` mask group in a device space the clause states the
  classic weights outright, `mupdf` and `ghostscript` depart from it there, and this tree is
  right for a reason rather than by permission. **The open half is the other one**: §11.6.6's
  conversion into a `DeviceGray` or `CalGray` blending space for a page or an isolated group,
  where no such sentence applies. Even there the ranking is weaker than it looks — §10.3's own
  subject is "CIE-Based colour to device colour" and this conversion has a device source,
  §10.3.2 conditions its remapping on device spaces that "do not match that of the raster output
  device" while this processor's `DeviceRGB` is that device's sRGB, and the one grey round trip
  the standard writes out, §11.3.5.3's for the non-separable modes, is §10.4.2.2's pair, under
  which grey to RGB and back is the identity. So the decision is one half the size it was, it
  is still this tree's, and it is still not taken. The two would become two functions where
  `InkScale::grey_of` is one, which is now the *correct* shape rather than a cost.

## The way into a profile's press is the profile's, and the ICC `B2A` row is closed

**A `B2A` is needed, by the clause** (ADR 0796). §8.6.5.5 requires a blending-space profile to carry
"from CIE" information "because the group colour space shall be used as both the destination for
objects being painted within the group and the source for the group's results" — the second half
is the `A2B` this tree already sampled out, and the first is the conversion *in*, which ADR 0272
answered with a right inverse of that sampling so that an opaque mark came back exactly. §10.3.1
hands a CIE-to-CIE conversion to the ICC specification and §10.4.2.1 ranks that route above
§10.4.2.4's classic one for an ICC-enabled processor, so the profile's own table is the standard's
conversion in and the search was this tree's stand-in. `icc::Profile::to_device` reads `B2A1` over
`B2A0` in `mft1`, `mft2` and the v4 `mBA ` (matrix and M curves modelled), `Press` holds the
profile where it is bi-directional, and a colour goes in as an XYZ — its own for a CIE-based
source, sRGB's for a device one, with the compensation the way out applied undone. What an opaque
mark loses on the round trip is the profile's own residue, which is the producer's picture
rather than one tuned to come back. A profile without the table keeps the right inverse, and the
crawl holds none: `press_census` over all 145 archives finds every one of its 287 profile presses
(187 page groups, 94 output intents, 6 `/DefaultCMYK`) carrying a `B2A` this tree evaluates, while
`doc/pdf.js` names no profile press at all.

**A one-component CIE-based mask group is composited in its own component and weighed by the
device branch** (ADRs 0796, 2552): `CalGray` or an `ICCBased` 'GRAY' `/CS` on a `/Luminosity` group
is painted in its component under `Compositing::Calibrated`, `/BC` is that component, and the
component is the luminosity, because the owner's answer A23 chose §11.5.3's device branch over its
colorimetric `Y` for every mask group. `bug1721218_reduced.pdf`'s eight such groups are the corpus
witness.

~~**What is left of §11.3.4 and §11.5.3 together is three components**~~ — **drawn** (ADR 0797), in
both places: a `CalRGB` or `ICCBased` 'RGB '
page, isolated group or mask group composites the space's own components under
`Compositing::Additive`, and the conversion out is `pdf_render::ColourCube` — not a sampled
3 → 3 grid, because the device's transfer function is fifteen levels of 255
steep at black on a linear space, but one curve per component, a grid of linear light and the
device's own curve, which is §8.6.5.3 and a matrix profile *exactly* from eight corners. A mask
group in such a space is weighed by EXAMPLE 2's `DeviceRGB` weights, `pdf_render::Luminance::device_rgb`,
the device branch A23 chose (ADR 2552), so `issue21346.pdf`'s sRGB group at an encoded 0.25 draws the
0.25 that nine renderers draw.

~~**What §11.3.4 keeps is the route-into-grey choice below and nothing else. What §11.5.3 keeps is
two shapes**~~ — **both are drawn** (ADRs 0850, 0851, 0856, 0857).

- **A three-component *table* profile as a mask group's `/CS` is drawn.** §11.5.3 branches on
  the *kind* of the space and not on the shape of its arithmetic, so a profile with no
  decomposition into three curves takes the same colorimetric branch: its `Y` is sampled at 33
  points an axis over the profile's own `A2B` — the samples `ColourCube` already takes for the
  conversion out of the same profile — and `pdf_render::Luminance` interpolates it trilinearly.
  The route is asked of `Presses::rgb_route`, because 36 000 profile evaluations once per
  soft-mask dictionary is what `6081357.pdf`'s 912 masks would have cost. **Population: zero**,
  in `doc/pdf.js`'s 964 documents and in the 65 720 of `CC-MAIN-2021-31` that
  `luminosity_mask_census` opens. It was drawn anyway because what stood in its place was not a
  documented choice but a *silence*: the device branch's weights on a CIE-based space, with no
  report.
- ~~**A four-component profile as a mask group's `/CS` is reported**~~ — **drawn as §11.4.7's
  pair of rasters inside the mask** (ADRs 0856, 0857). The population is **3417 groups in 181
  crawl documents** (ADR 0850). `pdf_render::SoftMask::black` is the second
  command list with its own backdrop, `Luminance` grew a four-axis grid, `render-cpu` draws a
  second buffer and `render-gpu` a second scene, and the confined protocol tags the pair.
  **The pair is *unconditional* here**: `Command::Group`'s pair
  is skipped where nothing inside the group composites, because a group's four components are
  converted to the device at the end and an opaque `Normal` mark carries its colour through
  whatever space it was carried in; a mask's four are converted to **one number** that is a
  function of all four however opaque the marks are, so the second run is taken whenever the
  space has four components. The `Y` itself is `Press::luminance`, `PRESS_SIDE⁴` samples of the
  profile's own `A2B` at the very points `sample_press` samples for the conversion out, built on
  first use because almost every press a document names is a page's and carries no mask.

## §11.7.2's second sentence, which does not block the population

§11.7.2's second sentence reads:

> If the colour space of a graphics object within the group is not equivalent to the group's
> blending colour space, then it shall be converted to the group's colour space , and all blending
> and compositing computations shall be done in that space

and §11.7.5.3 does not name §10.4.2.4 as that conversion. The bullets that
name the black-generation and undercolour-removal functions are §10.4.2's side of §10.4.2.1's fork;
the paragraph above them chooses a *target* and leaves the algorithm to whichever branch the
processor is on. What that paragraph licenses was the third of the three routes this file listed — a right inverse of the
press, with gamut mapping where no preimage exists. The two measurements this section recorded as
"where the next round will be tempted" were both offers to take a shortcut without a clause, and
neither was taken: exempting `DeviceGray` would have put black text at `#231F20`, and taking
§10.4.2.4 as written would have moved every `DeviceCMYK` pixel on every page.

## How the population was found: the blending space was the wrong four documents

**This file said "4 documents, all `/DeviceCMYK`" for eighteen sessions and three of the four were
reported for the wrong reason or for no reason at all.** §11.6.6 gives a group's `/CS` effect "[f]or
isolated groups" and then hands every other case to the parent — "[f]or non-isolated groups, or if
no group colour space is specified, the group colour space shall be inherited from the parent group
or page" — and §11.4.7 puts the *page group* under that inheritance: its `/CS` "shall serve as the
default blending colour space for each page", and "[a]ll page-level compositing shall be done in the
default blending colour space of the page".

So `issue14200.pdf` was reported for a `/DeviceCMYK` on a group that states no `/I`, on a page that
states no `/Group` at all — nothing on it composites anywhere but the device's components, and the
report has gone. And five documents were departing in silence, because nothing in this tree read
§11.4.7's entry: `bug1365930`, `bug1703683_page2_reduced`, `issue12798_page1_reduced`, `issue13520`
and `personwithdog` all state a page group of `/DeviceCMYK`, so **every mark on those pages
composites in ink**. Nothing on `bug1365930`'s first page composites, so the space cannot change a pixel there.
**All five are drawn in ink** (ADRs 0263, 0276).

`crates/pdf-model/examples/group_space_census.rs` is what says this, and the thing that made it say
anything is printing the *effective* space beside the declared one. 115 of the 974 documents state a
page group `/CS`; 7 of those name a space that is not the device's three components; 71 group
dictionaries declare `/DeviceCMYK` and 96 groups actually composite in it.

## How it was priced (ADR 0251), and what survived that pricing

**A second raster format was thought to be genuinely required, and ADR 0217 gave the wrong reason
for it; the requirement itself is withdrawn (ADR 0262), below.** The
reason was "a painted group's result is three components"; the number of components has nothing to
do with it. §11.3.3 under `Normal` is a weighted average — §11.3.6: "the compositing formula
collapses to a simple weighted average of the backdrop and source colours" — and a convex
combination passes through an **affine** map unchanged. So the only question is whether the
conversion out of the blending space is affine over the colours the group composites.

Measured per component over 200 000–300 000 random pairs (ADR 0251):

| the conversion | worst gap between the two orders of operation |
|---|---|
| §10.4.2.5's classic `1 − min(1, c + k)`, no channel over one unit of ink | **3.3 × 10⁻¹⁶** |
| the same, with the clamp reached | 117 of 255 |
| the same, with the clamp **deferred** onto three unclamped components | **3.4 × 10⁻¹⁶** |
| **this tree's multilinear interpolation of the ink cube** (ADRs 0009, 0042) | **48 of 255** |

Under the standard's own classic formula the collapse is exact, and the clamp is deferrable by
ADR 0220's trick one clause over. Under the conversion this project chose it does not collapse at
all, because multilinear interpolation carries products of the four inks. Half of registration black
over paper is `[76.0, 66.1, 63.9]` in `DeviceCMYK` against `[127.5, 127.5, 127.5]` on the device —
**51.5 of 255**, and `compositing_in_cmyk_is_not_compositing_in_the_device_and_this_is_the_gap` pins
it and its control.

**ADR 0251 concluded from this that a four-component raster was owed**, and the arithmetic above
is right while that conclusion is not: §11.3.4's per-component formula makes four components two
rasters, which are built (ADR 0262). What the arithmetic still decides is that
compositing in ink is a *different picture* and worth having — 51.5 of 255 at the fixture, +0.100
of 255 over the whole of `personwithdog.pdf` — and that §10.4.2.5's classic conversion is not the
way to get it, because it is 115 of 255 out at the cube's corners.

## The non-isolated group, and why it fell

**A second accumulator the clause divides out again.** §11.4.4's NOTE 4 advises keeping Table
140's group alpha apart from the composite alpha, because NOTE 3's backdrop removal divides by
the first; this file, ADR 0234 and the ledger all concluded that one premultiplied raster
therefore cannot do it. The quantity the removal divides out is **multiplied straight back in**
when §11.3.3 composites the group's result onto the same backdrop, so with the Normal blend
function at the `Do` the pair collapses — exactly, for every backdrop alpha and every blend mode
inside the group — to

```text
result = (1 − w) × backdrop + w × (elements composited onto the backdrop)
```

with `w` the group's constant alpha times its soft mask. `w = 1` is NOTE 5's flattening. So the
display list gained one flag (`Command::Group`'s `isolated`), `render-cpu` seeds the group's
buffer from the surface and writes that line in one pass, and two corpus documents lost their
only report. ADR 0237 has the derivation, the 200 000-case check against the clause's own
formulas, and the three fixtures.

### What that left behind

1. ~~**A non-isolated knockout group whose elements blend *and* whose rule can show**~~ — the same
   sentence one clause over. §11.4.6 composites each element with the group's *initial* backdrop,
   which for a non-isolated knockout group is the page, so the two stages are not the pair
   `Command::Shaped` states. **Two of the three corpus witnesses once named here were not this
   item**, by the clause read against them (ADR 0307): `knockout_blend_multiply.pdf` is one element, which has nothing to knock out, so
   §11.4.6's initial backdrop *is* §11.4.4's immediate one and the group takes ADR 0237's
   construction; and `knockout_inner_backdrop.pdf` is a non-isolated group inside an **isolated**
   knockout group, which NOTE 6 gives that group's transparent initial backdrop — so it is
   §11.4.5's isolated group by definition and is drawn as such.
   **`issue18032.pdf` is closed** (ADR 0327), by exactly the
   construction the arithmetic here priced: the display list states the pair of flags, every
   element arrives as a `Command::Shaped`, and `render-cpu` keeps the initial backdrop beside the
   accumulation with a scratch per element — `f × E = S − (1 − f) × B` recovering stage a)'s
   shape-1.0 composite from an ordinary draw. One backend rather than three: the other two refuse
   by name and the frame goes to the oracle, which is the deliberate cost recorded there.
2. ~~**A blend mode at the `Do`**~~ — **built, ADR 1107**: NOTE 4's second accumulator is the
   elements run again onto transparency, and `render-cpu`'s `remove_the_backdrop` performs NOTE 3's
   removal; `render-raster` draws it through raster's own reading of the same clause (ADR 1307). A *knockout* group under a mode at its own `Do`
   takes the same step on the oracle: `knockout_on_backdrop` keeps §11.4.8's group alpha beside
   its accumulation and hands the caller Table 139's result (ADR 1305).
3. **`render-gpu` refuses the command**, because a Vello layer begins transparent and cannot be
   seeded from the surface; the frame goes to the CPU backend, which is what `CLAUDE.md` keeps
   that backend for. **`render-raster` draws it** (ADR
   0274): `raster_scene::GroupSpec` gained Table 145's `/I` at `89d7dd77`, which is exactly what
   `doc/QUORRA_FEEDBACK.md` §16 asked for, and the flag passes straight through. Three of the four
   corpus pages that had moved from `agree` to `refused` went back to `agree` — this time about
   the picture the clause states rather than about the one both backends were substituting — and
   the fourth turned out to be §11.4.7's, which is the row above.

## The knockout shape, and why it fell

**A shape is a second quantity a *command* can state, where the other two are second quantities a
*buffer* has to hold.** §11.6.4.2 gives an object's shape from its geometry alone; §11.6.4.3's soft
mask and §11.6.4.4's constant are opacity. So `pdf_render::Command::Shaped` carries the object
beside a second command — the object with those two removed — whose drawn alpha *is* the shape, and
a group's shape is the union of its elements'. §11.4.6's two stages then come to
`P' = (1 − f) × P + S` in premultiplied form, which both backends draw as Destination-Out with the
shape and then **Plus** with the object. ADR 0234, and its third fixture is the one that pins the
Plus: source-over there is 32 of 255 out at a half-covered pixel under a half-opaque mark.

### What that left behind, each reported by name and each with no corpus witness

1. ~~**An element whose one alpha carries both quantities in a raster.**~~ — **closed, ADR 1017**, and not by keeping two channels: the *kind* is
   decided where the image is decoded (`SampleAlpha` — a stencil, an explicit `/Mask` or a
   colour key is *shape* by §11.6.4.2, an `/SMask` or `/SMaskInData` is *opacity* by §11.6.4.3, a
   stencil under its own `/SMask` is both), and a shading needs no bit at all because its colours
   are opaque before §11.6.4.4's constant is folded in (`Shading::opaque()`). A knockout group
   states the shape of either instead of reporting, and the stencil under its own soft mask — whose
   two quantities one raster would multiply, in a file Table 87 permits (ADR 1022 section 5) — is
   kept as a pair on every image route (ADRs 1218, 1279) and, painted through a pattern, as two
   masks, the product drawn and the stencil its shape (ADR 1301).
   A shape channel on *every* command is not owed: §11.4.6 is the one reader of the pair the
   standard has, and §11.3.7.3's NOTE 2 licenses the product everywhere else (ADR 1340).

   **Where the bit lives took two rounds and the second reversed the first.** ADR 1017 put it
   beside the interpreter's own record of what it drew, keyed by the raster's identity, because
   `pdf_render::Image` is built by literal in six crates that round was not given and serialised by
   `viewer-confined`'s codec. ADR 1022 made it the field the entry asked for. The count that
   justified the record had not changed; the *readers* had — §11.7.4.4's and §9.3.8's implicit
   knockout groups ask the same question from `path.rs` and `text.rs`, which a record inside
   `MaskCache` could not answer, so every `B` and every text object holding an image kept the
   report until it was. A record keyed by identity is a substitute with an expiry date, and a
   second reader is what expires it.
2. ~~**§11.6.4.3's `/AIS`.**~~ — **closed, ADR 0415**, and the construction is an identity: composing
   the mask and the constants *into* the shape yields the element back. §11.6.4.2 makes an elementary object's intrinsic opacity 1.0 everywhere and the flag hands
   the mask and both constants to shape, so §11.3.7.2's source opacity is 1.0 and §11.3.7.1's alpha
   is the source shape: the shape command is the element with its blend mode dropped. **The population**: nine corpus documents state the entry, and since ADR 0327
   scoped the flag, measured over every page of all nine, not one of their knockout groups
   reaches the refusal. The world population was **1 of 65 944** crawled web documents. What is
   refused in its place is a *scope*: a group whose content painted under **both** readings, and
   nothing else. A non-isolated group used as an element was never a shape gap — §11.3.7.2 makes a
   group's shape the union of its elements', accumulated on transparency, whatever its isolation
   (ADR 1205) — and the one construction that refused such an element for §11.4.6's NOTE 6 takes it, wherever the knockout group composites its elements against an initial backdrop it keeps
   (ADR 1256). **Which knockout groups those are is a field rather than a guess** (ADR 1265):
   `Interpreter::enclosing_knockout` carries §11.4.6's own "isolated or non-isolated" as a kind, so
   the non-isolated enclosing group — which keeps its initial backdrop and clones it per element —
   takes the own-backdrop construction, and under an *isolated* one §11.7.4.4's implicit group is
   drawn on the transparent backdrop NOTE 6 gives it, where §11.3.6 leaves a blend mode no effect
   (ADR 1301). The record of which readings content painted under is restored by `Q`, never forgets
   a reading something was painted under, and is kept at paint time for a path's portions
   (ADR 1301), for a tiling cell — whose reading is its own, from §8.7.3.1's state — and for a
   text object and each of its glyph pairs; a group or cell whose raster is its own shape keeps
   its readings out of the enclosing record (ADR 1306). Content that paints under both readings
   is read element by element: where a scope turns from one reading to the other, what it painted
   so far states its shape under its own reading beside itself, and the seals come off wherever
   the element did not become a knockout group's (ADR 1319). A group or cell under the other
   reading whose raster is not its shape has its content sealed the same way. What is still
   refused by name is an element whose shape cannot be stated at all, which no route reaches.
3. ~~**`render-raster` refuses a `Shaped` element outright**~~ — **closed, ADR 0291.** The
   incident is the part worth keeping, because it took three rounds and each one was a different
   kind of wrong. §14 asked for Destination-Out and
   Plus and **both arrived at `89d7dd77`** (quorra's ADR 0025), weighted by shape rather than by
   the paint's alpha, which is what a `Shaped` command's second member already carries; one round
   then wrote the translation out and found neither mark could be *asked for*, for two independent reasons — `SceneBuilder::fill` refused a staged
   operator inside a knockout group, which is the one position `Command::Shaped` occurs in, and
   `group`, `stroke` and `image` carried no `Compose` at all while three of the four corpus pages
   state a `Shaped` whose halves are **groups** (§11.6.4.2 makes a nested group's shape the union
   of its elements'; only `knockout_smask.pdf` is a fill-and-fill pair). `doc/QUORRA_FEEDBACK.md`
   §14.2 asked for both lifts; quorra's ADRs 0032 and 0033 are both, at `2c9bdd0`.

   **What this side wrote is one rule rather than two constructions**: a half that is already a
   group states the operator on its own `GroupSpec`, and every other half is drawn inside a group
   of one element — the same arithmetic, and the only uniform route in a vocabulary that carries
   `Compose` on a fill and on a group and on nothing else. A stroke, an image and a fill whose
   paint is a sampled shading all take the second route, and a per-mark route would have been
   correct for some paints and silently wrong for the rest. **It is still written as a pair or not
   at all** — `Plus` alone saturates a premultiplied channel past its alpha, and the library states
   that as the caller's obligation because one mark cannot tell it whether the other is coming.
   All four corpus pages agree with the CPU oracle, and `quorra_states_what_it_will_not_stage` now
   holds the two constraints that *did* survive — a staged half may carry no blend mode (§11.3.5's
   implicit one-element group) and must be isolated (§11.4.4's backdrop would arrive inside the
   shape).
4. **`render-gpu`'s coverage path keeps its documented residue**: where the shape *is* the coverage
   it still draws the element with source-over after the Destination-Out, which weights the
   backdrop by `1 − f × opacity` a second time. Bounded and stated in `knock_out`'s own comment
   since the seventy-first session. Removing it means a Plus layer per element and the elements are
   §9.3.8's glyphs, so it wants a measurement before it is paid.

## The implicit knockout group was refused by its own neighbour

**§11.7.4.4's `B` and §9.3.8's text object were drawn flat wherever a part blended or wore a soft
mask, and the two corpus documents that showed it were both a `B` in one colour under a blend
mode** (ADR 1000). `transparency::knockout_group_elements` answered the two implicit
callers and refused both cases, while `knockout_elements` — forty lines above it, ADR 0234's
`Command::Shaped` for a form's knockout group — had stated a masked part's shape all along, and
§11.6.2's ledger row had recorded the refusal as deliberate. `implicit_knockout_group` is the
answer now, with the three fields the clauses leave to the parts: transparency where nothing
blends; one shared blend mode moved to the `Do` where §11.3.3 against §11.4.6's weighted average
makes it the same picture — affine in the source (Multiply, Screen, Overlay, Exclusion) or one
colour — on every backend; and §11.4.6's own backdrop otherwise, ADR 0327's construction, on the
oracle and not inside a knockout group (NOTE 6). `issue17215.pdf` and `issue14438.pdf` leave the
incomplete list once `path.rs` asks the new function, which is the three-line switch ADR 1000 §5
writes out for `path.rs` and `text.rs`; this file's own crates were the round's, and those two
were not. The same move would put a form's non-isolated knockout group whose elements share an
affine mode back on three backends — `issue18032.pdf`'s population — and is priced there as a
follow-up rather than taken.

## The form's knockout group took the mode to its `Do`, and a stated element was read as blending

**ADR 1000 §7 priced a form `XObject`'s non-isolated knockout group whose elements blend as
route 2's argument "extended unchanged", and that is how it is drawn
(ADR 1009).** `transparency::knockout::knockout_construction` tries the three constructions in the order
`implicit_knockout_group` does — transparency, the mode at the `Do`, the group's own backdrop —
and the second is tried before the third because every backend draws it. Two things the pricing
did not say are needed, and both come from reading the derivation for what it needs rather than
what it was written against: an element of zero opacity has weight 0 everywhere, so it contributes
no colour, need not share the mode, and — under the opacity reading — still knocks out what is under
it; and where exactly one element carries colour, `K / Σwᵢ` is that colour at every pixel, so *any*
mode moves, §11.3.5.3's non-separable ones included. `issue18032.pdf`'s group was neither of the
shapes the pricing named — its elements are a nested group holding a shading under `/BM /Color`
and a nested group at `ca 0` — and it takes the construction on exactly that reading, drawing
zero pixels differently from the own-backdrop construction at scale 2 and on three backends
rather than one. Its name comes off `render-raster`'s `REFUSED_BEFORE_THE_SCENE`, which is that
crate's list.

**Found on the way, and it was a report about nothing**: `command_blends` fell to its
non-exhaustive arm for a `Command::Shaped`, so a knockout group drawn on transparency with a
stated element was reported as "non-isolated, and an element blends with the backdrop it excludes"
whenever Table 145 said `/I false`. A stated element blends as its object does. No corpus
page carried the report, because every corpus knockout group with a stated element is `/I true`.

What the own-backdrop construction still keeps, and keeps on the oracle alone: coloured elements
under two modes, or under one mode that is neither affine in its source nor applied to one colour.
And the two elements §11.4.6 could neither draw nor state — an image whose samples may be shape
or opacity, a shading that is not opaque — are stated (ADR 1017): the *kind* of an image's
alpha is carried beside its value and a shading's is opaque by construction. §11.3.7.2's row's
argument is the whole of it: nothing but §11.4.6 reads a shape
apart from an opacity, and there the shape is stated. One thing ADR 1017 took back to the
clause rather than the vote: `mupdf` and `ghostscript` let colour survive under a soft mask's zero
inside a knockout group; §11.6.4.3 makes that opacity and §11.4.6's NOTE 5 gives the backdrop, so
this tree does not follow them — and if the owner ever wants Acrobat's picture, that is a
`doc/questions/` item, not a rewrite.

## §11.7.4.3's overprinting mode is 2.8% of the web, and `render-raster` draws it

**ADR 1158 section 4 left the frequency unmeasured and handed the census here; ADR 1178 is the
count.** `crates/pdf-model/examples/overprint_ink_group_census.rs` asks the interpreter's own
verdict — `DisplayList::overprints()`, the commands whose `blend()` is `BlendMode::Overprint`,
the non-isolated group the clause's last paragraph builds around one, and
`Unsupported::Overprint` — so a change to the rule moves the number and not the predicate. A
document no object of which carries Table 58's `/OP` or `/op` is not interpreted at all, which is
what makes it affordable over 65 944 documents.

**1799 documents and 9890 pages paint under the mode**, 27 462 715 marks; that is 2.7% of the
documents that open, against the single corpus witness the feature was built against. **146
documents and 494 pages do it under a non-Normal blend mode** — §11.7.4.3's implicit group — with
42 107 of the 43 231 marks under `Multiply`. And **not one crawled page carries an
`Unsupported::Overprint`**: both remaining reports are §11.4.6 NOTE 6's knockout case, and the web
reaches neither. ADR 1241 moved the population by 11 documents and 27 pages, which is what a
`Separation` reverting to `DeviceCMYK` entering the first bullet is worth on the web. **Both of
those reports are gone as of ADR 1265**: §11.4.6's NOTE 6 gives a direct element of a *non-isolated*
knockout group that group's initial backdrop, which ADR 1256's construction hands each element a
private clone of, so `Interpreter::non_isolated_group` states which backdrop the note gives it
instead of refusing the position, and `implicit_group_statable` is gone with them.

So the row this file gains is a backend one rather than a reading one. `render-raster` draws the
mode through raster's `Compose::DestOver` and `Compose::DestOverIn`, built in `raster/` from the
clause alone (ADR 1295), and the §11.4.4 result step under a non-Normal blend that §11.7.4.3's last
paragraph asks for through raster's second accumulator (ADR 1307), which is what took
`issue12798_page1_reduced.pdf` to agreement. `render-gpu` refuses every page *and* every group compositing in four components before it reaches
the overprint test, so what its own refusal takes off it is the one position left over — a
§11.6.5.1 soft-mask group with four components on a page whose space is the device's (ADR 1182
section 2).

**What it would take, and it is one Porter-Duff operator.** Substituting §11.7.4.3's two values of
`B` into §11.3.6's formula collapses it: a kept component composites destination-over, every other
source-over, one union alpha (ADR 1182, held against `render-cpu`'s own compositing function). Of
the 27 462 715 marks, 13 786 113 keep all three channels, 13 663 468 keep none, and **13 134 keep a
proper subset** — so **9670 of 9890 pages and 1702 of 1799 documents need nothing but
`Compose::DestOver`**, and the per-channel choice is 97 documents. Both are built: destination-over
as one blend state in every lane, the per-channel choice through a layer composited by §11.3.6's
formula (ADR 1295, which closed `doc/QUORRA_FEEDBACK.md` section 49 on `doc/questions/A76`).

**The flag itself is no longer wider than the marks** (ADR 1181): it was set where the mode was
*computed*, so 177 of the 10 040 pages carrying the verdict had no command under it, and the
verdict is now settled against the commands the finished list holds. The census's own column for
it is zero.

## What the five precedents have in common, and what the sixth was instead

`ImageSource` carries a raster the list *names* (ADR 0210), a mask group is painted in the one
quantity §11.5.3 composites (ADR 0220), a knockout element states its shape beside its colour
(ADR 0234), a group names the backdrop its elements composite onto (ADR 0237), and a page's four
components are a second *list* beside the first (ADR 0262). In each the missing quantity turned out
to be sayable in a command — three times as a second command or a second raster, twice as a flag or
a field over an identity nobody had derived.

**The sixth was not a quantity at all**, and that is why this paragraph used to end by saying it was
unsayable: a conversion *into* the blending space is a function rather than a value, and no display
list can carry one. What it needed was not a command but a **branch decision** — §11.7.5.3 names the
conversion's target and §10.4.2.1 ranks the algorithms, so the conversion in belongs on whichever
branch the conversion out is on, and a right inverse of the ink cube is what that branch means here
(ADR 0263). **The seventh is the fifth's shape one scope down and closed the same way** (ADR 0327):
a group's own four components are a second command list beside the first with the conversion out as
a value — `pdf_render::GroupBlending` — and §11.4.6's other backdrop is a *discipline* over buffers
a backend already has rather than a new quantity, the initial backdrop retained beside the
accumulation. What the residues left in the table still need is a conversion **between two
presses**, per pixel, at a group boundary — a function of a function, which really is not a
quantity a command could name, and which no corpus document asks for.

## The cube into a parent's space has identity curves, and that is what the "non-affine route" is

**Answered, and half of it by the clause** (ADR 1254).
This file and §11.3.4's row carried a question about the non-affine route into a blending colour
space. `Lab` is not part of it: §11.3.4 says the Lab space and lightness-chromaticity `ICCBased`
spaces "shall not be used as blending colour spaces because the compositing computations in such
spaces do not give meaningful results when applied separately to each component", so a file
naming one is the document's failure and not a route anything here owes.

Nor is anything left non-representable. `pdf_render::ColourCube` is per-axis input curves, a
`side³` grid and an output curve — a sampled lookup, not an affine map — so it carries a
non-affine conversion as readily as a linear one. What it carries *badly* now has a number.
`transparency::into_parent::into_parent_cube` samples `parent_channels` at `INTO_PARENT_SIDE` = 33 with
**identity** input curves, which puts the whole conversion in the grid. Against evaluating that
conversion directly — worst of 200 000 uniformly random colours, in levels of 255:

| side | `CalRGB` `/Gamma 2.2` | `CalRGB` `/Gamma 1` |
|---|---|---|
| 2 | 8.55 | 73.25 |
| 9 | 7.54 | 1.47 |
| 17 | 6.24 | 0.37 |
| 33, what is built | **4.66** | 0.09 |
| 65 | 3.40 | 0.04 |

A linear space converges the way a smooth function should. A gamma-2.2 one does not converge
usefully at all — quadrupling the side bought 1.26 levels — because the conversion's last stage is
an inverse gamma whose derivative is unbounded at zero, and a grid sampled uniformly in the
encoded domain cannot resolve it. `ColourCube`'s own doc comment already says this about the
device's transfer function; the parent's gamma is the same shape one conversion earlier.

**Built** (ADR 1267), and the fix was two curves rather than one: the conversion in is
`E ∘ L ∘ D` — the *device's* decoding, a linear stage, and the *space's own* encoding — so the
input curves carry `D` and the output curve carries `E`, which is where the unbounded slope is.
The grid between them is then the linear stage alone, exact at two samples an axis wherever the
space encodes its three components alike. Where it does not, the output curve is their pointwise
maximum, whose inverse is the flattest of the three, and the grid carries each component's residue
against it — a slope of at most one, so nothing steep is asked of the grid. Worst of the same
200 000 colours, in levels of 255: `/Gamma 2.2` **0.88** against 4.66, `/Gamma 1` **0.0003**
against 0.09, `/Gamma [1.8 2.2 2.4]` **3.96** against 6.32, and a one-component `CalGray` parent
**0.0002** against 1.70. A profile whose conversion in is a lookup table has no stage to separate
and keeps the sampled grid. One page of the 974 tracked documents draws a different display list
and no pixel moves.

## A plane per spot ink, which is the other half of §10.8.3's step a)

**All four stages are built, on every page whatever its group composites in** (ADRs 1281, 1311,
1317, 1329). §10.8.2's worked example needs a
buffer per colourant: two spot inks over one area cannot combine while a spot reverts to the group's
four process components as it is painted (§11.7.3). The shape follows ADR 0262's two rasters for
four process components — §11.3.4 composites per component and a raster holds three, so `S` spot
colourants need `ceil(S / 3)` planes beside the two process ones, and the content stream is
interpreted once per plane.

**What stage one built.** `pdf_model::colourants::spot_colourants` is step a)'s "[t]he PDF
processor determines what process colours and possible spot colours the simulated device is to
have": the page's `Separation` and `DeviceN` colourants, read off its resources, patterns,
shadings, forms, images, Type 3 fonts and annotation appearances before the first mark, less
§8.6.6.4's `All` and `None`, the four reserved process names and an `NChannel` space's Table 71
components, and never through a soft mask's group (§11.7.3). `pdf_colour::colour::Plane` is what
`Half` was, and `content::in_planes` interprets the page as a sequence of planes.

**What stage two built — the model.** Under the reader's simulation a page naming a spot colourant
is separated: `content::separate` interprets it once per plane under
`Compositing::Subtractive(plane, press, DeviceSpots)`. The press is the page's own
four-component blending space, or for a page whose group names no `/CS` the one step a) consults,
§14.11.5's intent or the assumed inks (`content::simulated_press`). `ColourSpace::Separation` and
`::Simulated` carry their colourant names; `Plane::Spot(n)` carries colourants `3n` to `3n + 2`.
`DeviceSpots::paint` is §11.7.3's paragraph, one classification (`SpotSet::named`) read by the paint
and the overprint question alike: a colourant with a plane is painted directly with its tint
transform ignored (§8.6.6.4), every component a mark does not name is "an additive value of 1.0",
`All` paints every plane, a process-named `Separation` paints the process plane only in the device's
own press, and an `NChannel` space is evaluated per component. Groups pass the spot planes through
(§11.7.3's first bullet, `Interpreter::spot_group_compositing`); soft masks carry none;
`DeviceSpots::overprint` is §11.7.4.3's two bullets one plane wider, under either overprint mode. The
bound is `colourants::MAX_SPOT_PLANES`, sixteen, set against `examples/spot_depth` over the crawl, and
a mark in a colourant past it reverts and is named on the page's report
(`Unsupported::SpotColourantsWithoutAPlane`).

**What stage three built — the vocabulary.** The separated page is the page drawn: the
interpretation's display list is the chromatic process plane carrying the black one and the spot
planes (`DisplayList::set_separated`, `pdf_render::SpotSeparation`), each colourant with its name and
step b)'s flat XYZ over the matte's white at 256 tints, read from the space that states the
colourant most directly — a `Separation` naming it, or a `DeviceN` space's `/Colorants` entry where
it is that colourant's `Separation` (Table 70's key rule, ADR 1338), before a `DeviceN`'s tint transform with the component alone (`colourants::SpotColourants::flat_curves`)
— and the two sampled conversions around the multiply (`colour::separation_conversions`).
`GroupBlending::FourComponents` gains nothing, because on a spot plane a group passes the spot
colours through and carries no conversion. `DisplayList`'s `Debug` prints the field only where there
is one, so `raster_golden` does not move (trap 41). `viewer-confined`'s codec carries it as the
page's fourth blending shape. §11.7.4.2's Normal is substituted on every spot plane where the mode
is not separable or not white-preserving (`BlendMode::on_spot_colourants`), after the planes are
checked against one another.

**What stage four built — the backends.** `render-cpu` and `render-raster` draw every plane and
`pdf_render::resolve_separation` runs steps b) to d) over them — each plane composited over the
white matte in its own components, the process pair through its press and the spot colourants
through their curves to flat XYZ, multiplied, and converted to the device; `render-raster` does it
with the construction its pair already uses, one more whole render per plane. `render-gpu` refuses a
separated page by name and the CPU backend draws it. `tests/spot_press.rs` holds the pixels against
hand-worked values.

**What the residue built — a group that is not a press** (ADR 1329). §11.7.3 passes a spot colour
through "the enclosing transparency group or page" whatever its space, so a page whose group is
`/DeviceRGB`, `/DeviceGray`, `CalGray`, `CalRGB` or `ICCBased` is separated too: its process
separation is the page in its own space, where a spot mark paints the components white
(`Compositing::paint_beside`, the run's `Interpreter::spots_beside`), and the list carries the spot
planes beside the conversion that carries it onto the press's four inks
(`DisplayList::set_spot_planes`, ADR 3857, ADR 3895), where they are multiplied in as a press page's
are (`separation::resolve`). No process name is the device's on such a page or inside such a group on a
spot plane (`DeviceSpots::outside_native`). The spot planes are held to the process plane by
`DisplayList::shape_digest`, so a group drawn in a space of its own no longer gives a page up; a run
in the simulated press takes its four components as the space in force; a press that cannot hold a
group inside a device page gives way to the device's components; a colourant whose own space does
not parse has no plane; and a separation still given up is on the page's report
(`Unsupported::SeparationGivenUp`). `examples/spot_depth --separate` names each.

**What an image or a shading paints is named too** (ADR 8038): an image's Table 87 `/ColorSpace`, a
shading's Table 77 `/ColorSpace` under `sh` and under a shading pattern's mark, and a plain stencil's
fill colour are each asked where they paint, so a colourant past the sixteen planes is named on the
page's report whatever mark painted it. **Nothing on this section is left.**
