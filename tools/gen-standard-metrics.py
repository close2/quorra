"""Regenerate the standard-14 metric tables in `crates/pdf-font/src/standard_metrics.rs`.

Reads Adobe's Core 14 AFM files in `data/standard-fonts/afm/`, the metrics ISO 32000-2
§9.6.2.2 means by the standard 14 fonts' metrics (`data/standard-fonts/PROVENANCE.md` says
where the files came from and under what notice). Only the width tables are generated; the
module documentation, the `StandardFont` type and the tests around them are written by hand
and are preserved.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
SRC = ROOT / 'data/standard-fonts/afm'
OUT = ROOT / 'crates/pdf-font/src/standard_metrics.rs'

# Adobe Technical Note #5004's character metrics lines: `C code ; WX width ; N name ; B ...`.
CHAR_METRIC = re.compile(r'^C\s+-?\d+\s*;\s*WX\s+(-?\d+)\s*;\s*N\s+(\S+)\s*;')

fonts = {}          # name -> dict(glyph -> width)  or  int for fixed pitch

for afm in sorted(SRC.glob('*.afm')):
    widths = {}
    inside = False
    for line in afm.read_text(encoding='latin-1').splitlines():
        if line.startswith('StartCharMetrics'):
            inside = True
        elif line.startswith('EndCharMetrics'):
            inside = False
        elif inside:
            m = CHAR_METRIC.match(line)
            if not m:
                raise SystemExit(f'{afm.name}: unreadable character metrics line {line!r}')
            widths[m.group(2)] = int(m.group(1))
    # The Courier faces are one pitch, which the module states as a single number rather than
    # as a table.
    fixed = set(widths.values())
    fonts[afm.stem] = fixed.pop() if afm.stem.startswith('Courier') and len(fixed) == 1 else widths

print(f'fonts: {len(fonts)}', file=sys.stderr)
for name, value in fonts.items():
    kind = 'fixed pitch' if isinstance(value, int) else f'{len(value)} glyphs'
    print(f'  {name}: {kind}', file=sys.stderr)

EXPECTED = {
    'Courier', 'Courier-Bold', 'Courier-Oblique', 'Courier-BoldOblique',
    'Helvetica', 'Helvetica-Bold', 'Helvetica-Oblique', 'Helvetica-BoldOblique',
    'Times-Roman', 'Times-Bold', 'Times-Italic', 'Times-BoldItalic',
    'Symbol', 'ZapfDingbats',
}
missing = EXPECTED - set(fonts)
extra = set(fonts) - EXPECTED
if missing or extra:
    print(f'MISSING {missing}  EXTRA {extra}', file=sys.stderr)
    raise SystemExit(1)

# Rust identifiers for the fourteen faces, in the specification's own order.
VARIANTS = [
    ('Courier', 'Courier'), ('CourierBold', 'Courier-Bold'),
    ('CourierOblique', 'Courier-Oblique'), ('CourierBoldOblique', 'Courier-BoldOblique'),
    ('Helvetica', 'Helvetica'), ('HelveticaBold', 'Helvetica-Bold'),
    ('HelveticaOblique', 'Helvetica-Oblique'),
    ('HelveticaBoldOblique', 'Helvetica-BoldOblique'),
    ('TimesRoman', 'Times-Roman'), ('TimesBold', 'Times-Bold'),
    ('TimesItalic', 'Times-Italic'), ('TimesBoldItalic', 'Times-BoldItalic'),
    ('Symbol', 'Symbol'), ('ZapfDingbats', 'ZapfDingbats'),
]

out = []
for ident, name in VARIANTS:
    value = fonts[name]
    if isinstance(value, int):
        continue
    const = ident.upper() + '_WIDTHS'
    entries = sorted(value.items())          # sorted so lookup can binary search
    out.append(f'/// Advance widths for `{name}`, sorted by glyph name.')
    out.append('#[rustfmt::skip]')
    out.append(f'static {const}: [(&str, u16); {len(entries)}] = [')
    row = []
    for glyph, width in entries:
        row.append(f'("{glyph}",{width}),')
        if len(row) == 4:
            out.append('    ' + ' '.join(row))
            row = []
    if row:
        out.append('    ' + ' '.join(row))
    out.append('];')
    out.append('')

# Only the tables are generated; the module's documentation and lookup code are written
# by hand and preserved across regeneration.
existing = OUT.read_text()
marker = '/// Advance widths for `Helvetica`, sorted by glyph name.'
head = existing.split(marker)[0]
tail_start = existing.find('#[cfg(test)]\nmod tests')
tail = existing[tail_start:] if tail_start != -1 else ''
OUT.write_text(head + '\n'.join(out) + '\n' + tail)
print(f'wrote {OUT}', file=sys.stderr)
