# ADR 9816 — A destination profile the page is drawn through becomes its default colour space, or is replaced at a loss

Status: accepted (`doc/questions/A2659`, the owner, 2026-12-22). Extends ADR 2007, whose refusal of a profile this
reader draws through it retires.

> **Amended by ADR 10694**: the profile the intent takes is an object of its own, and the producer's object keeps its bytes.

## The problem

ISO 19005-2 and ISO 19005-4 section 6.2.3 admit an output or a monitor profile over grey, RGB or CMYK as an output
intent's destination. ADR 2007 replaces a profile this reader cannot read, because the page was drawn without it. A
profile of another class that this reader can read is another matter: the page's device colours are drawn through it,
so writing another in its place moves them, and the file was refused.

## The decision

1. **The producer's profile becomes the page's default colour space** wherever ISO 32000-2 §8.6.5.5's Table 67 admits
   it in an `ICCBased` space: class `scnr`, `mntr`, `prtr` or `spac`, over the device space it stood in for, with
   the tags its own edition requires. It is written as `DefaultGray`, `DefaultRGB` or `DefaultCMYK`, by its number of
   components, where every other default this converter writes goes. The intent takes the profile named with
   `--output-intent-profile`, or the shipped one. §8.6.5.6 makes the default stand in for the device space, so each
   colour is drawn through the profile that drew it before.
2. **That answer costs nothing and is every profile's**, as ADR 2007's is. No row has to ask for it. `preserve` at
   the site names the choice of it and of nothing past it, and `keep-everything` and `no-data-loss` say so.
3. **A profile that cannot go there is replaced alone**, at the new loss `destination-profile-replaced`: a class ICC.1
   does not define, or defines for a transformation and not for a colour space, or a profile short of a tag. PDF/A-4f
   and PDF/A-4e file the profile as `rejected-destination-profile.icc`, where the document states the date ISO 32000-2
   §7.11.4.1's Table 45 requires of such a file. A document that states none converts without it: the loss is taken
   either way, and the report still names the profile. Where no page draws a colour through it,
   nothing moves and the loss is not asked.
4. **A CMYK profile drew more than `DeviceCMYK`.** This reader draws `DeviceGray` under such an intent as the press's
   black ink, and a transparent page may take its blending space from it. A default colour space reaches neither, so a
   file that does either takes the loss too, and keeps its `DeviceCMYK` colours through `DefaultCMYK`.
5. **A `DefaultCMYK` takes overprint mode 1 with it.** It makes a `DeviceCMYK` mark an `ICCBased` one, and either part's
   section 6.2.4.2 forbids the mode for such a mark painted with overprinting on. The graphics states that set it have it
   written 0, at the loss `overprint-mode`, as beside every other `DefaultCMYK` (ADR 2749). Where that loss is not
   authorised and the replacement is, the profile is replaced alone and the mode stays. So it is where a mark is blended
   in four components, where this reader composites by the mode (ADR 1978), and where the default cannot be written on
   every page. Where neither is authorised, the report asks for `overprint-mode`, the smaller of the two.
6. **The report names the profile, its class and what became of it** at every target, and `xmpMM:History` does where the
   packet takes an entry (ADR 9818).

## What each profile answers

| profile | a class `ICCBased` admits | any other |
|---|---|---|
| `as-shown`, `at-least-a-scan` | moved | replaced (`discard`) |
| `state-every-loss` | moved | replaced, the loss stated on the appended page |
| `no-data-loss`, `keep-everything` | moved (`preserve`) | stops |
| `only-metadata-loss`, `refuse-any-loss`, `derive-attachments`, `factur-x` | moved | stops, as before: none of them names the site |

The owner asked for a mitigation that does not refuse under the two profiles for the screen and refuses under
`no-data-loss`. The answer names no word for `state-every-loss`. That profile exists to convert a file and say what
went, and the owner has since called a refusal the worst outcome for the person who holds the file, so it replaces the
profile and states it. The other profiles keep what their files already say.

## What was weighed

- **Restating the class** would keep every colour and state that a scanner is a monitor. Nobody made that claim (ADR
  2007).
- **Replacing in every case** moves a teal 48 levels of 255 in red on veraPDF's `6-2-3-t03-fail-a`, and moving the profile
  moves nothing there (`doc/questions/Q2659`).

## What it costs

A processor that reads the output intent as its destination is told of a device the producer did not name. The
survey is walked for a file failing the row.
