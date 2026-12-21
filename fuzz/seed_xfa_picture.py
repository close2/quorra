"""Seeds `xfa_picture` from the picture clauses `xfa-form`'s own tests state.

Each seed is a picture, a NUL, and the canonical value the test pairs with it; a second seed per
picture carries a `localeSet` packet after another NUL, so the locale reader and the predefined
clauses it supplies are reached as well (review 2318-X09).

    python3 fuzz/seed_xfa_picture.py <xfa-form's picture.rs> <out-dir>
"""

import hashlib
import os
import re
import sys

LOCALE_SET = (
    '<localeSet><locale name="en_US"><calendarSymbols><monthNames><month>January</month>'
    "<month>February</month><month>March</month><month>April</month><month>May</month>"
    "<month>June</month><month>July</month><month>August</month><month>September</month>"
    "<month>October</month><month>November</month><month>December</month></monthNames>"
    "<dayNames><day>Sunday</day><day>Monday</day><day>Tuesday</day><day>Wednesday</day>"
    "<day>Thursday</day><day>Friday</day><day>Saturday</day></dayNames>"
    "<meridiemNames><meridiem>AM</meridiem><meridiem>PM</meridiem></meridiemNames>"
    "<eraNames><era>BC</era><era>AD</era></eraNames></calendarSymbols>"
    '<datePatterns><datePattern name="long">MMMM D, YYYY</datePattern>'
    '<datePattern name="med">MMM D, YYYY</datePattern></datePatterns>'
    '<numberPatterns><numberPattern name="numeric">z,zzz,zz9.zzz</numberPattern>'
    '<numberPattern name="currency">$z,zz9.99|($z,zz9.99)</numberPattern></numberPatterns>'
    '<numberSymbols><numberSymbol name="decimal">.</numberSymbol>'
    '<numberSymbol name="grouping">,</numberSymbol><numberSymbol name="percent">%</numberSymbol>'
    '<numberSymbol name="minus">-</numberSymbol><numberSymbol name="zero">0</numberSymbol>'
    '</numberSymbols><currencySymbols><currencySymbol name="symbol">$</currencySymbol>'
    '<currencySymbol name="isoname">USD</currencySymbol></currencySymbols></locale></localeSet>'
)

# A test's `("picture", "input", "canonical")` triple.
TRIPLE = re.compile(r'\("((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)"\)')


def main(source, out):
    os.makedirs(out, exist_ok=True)
    with open(source, encoding="utf-8") as file:
        text = file.read()
    seeds = set()
    for picture, _typed, canonical in TRIPLE.findall(text):
        picture = picture.replace('\\"', '"')
        seeds.add(f"{picture}\0{canonical}")
        seeds.add(f"{picture}\0{canonical}\0{LOCALE_SET}")
    for predefined in ("date.long{}", "date.med{}", "num.currency{}", "num.integer{}"):
        seeds.add(f"{predefined}\0{'2024-12-31' if predefined.startswith('date') else '-1234.5'}\0{LOCALE_SET}")
    for seed in sorted(seeds):
        data = seed.encode()
        with open(os.path.join(out, hashlib.sha1(data).hexdigest()), "wb") as file:
            file.write(data)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
