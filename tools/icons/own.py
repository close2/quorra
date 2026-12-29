"""The six pictures the family lacks, drawn on its 20 and 24 grids with its stroke (ADR 11128 point 2).

Each is a function of the grid. Positions are written in units of the 20 grid and scaled to the
grid asked for; the stroke is the family's own for that grid, 1 on 20 and 1.5 on 24, so it is not
scaled with the positions. All shapes are filled outlines under the nonzero rule: every solid is
wound one way, so overlapping ones unite, and a hole is wound the other way.
"""

import math

# The circle's cubic approximation: the control point distance for a quarter arc of radius 1.
KAPPA = 0.5522847498


class Pen:
    """Path data for one grid."""

    def __init__(self, grid):
        self.s = grid / 20
        self.t = 1.0 if grid == 20 else 1.5
        self.out = []

    def data(self):
        return "".join(self.out)

    def _p(self, *values):
        return " ".join(f"{v:.4f}" for v in values)

    def _move(self, x, y):
        self.out.append(f"M{self._p(x, y)}")

    def _line(self, x, y):
        self.out.append(f"L{self._p(x, y)}")

    def _cubic(self, *v):
        self.out.append(f"C{self._p(*v)}")

    def _arc(self, cx, cy, r, a0, a1):
        """Cubic pieces from angle a0 to a1 (radians, y down), continuing the current point."""
        pieces = max(1, math.ceil(abs(a1 - a0) / (math.pi / 2) - 1e-9))
        step = (a1 - a0) / pieces
        k = 4 / 3 * math.tan(step / 4)
        for i in range(pieces):
            b0 = a0 + i * step
            b1 = b0 + step
            c0, s0, c1, s1 = math.cos(b0), math.sin(b0), math.cos(b1), math.sin(b1)
            self._cubic(
                cx + r * (c0 - k * s0), cy + r * (s0 + k * c0),
                cx + r * (c1 + k * s1), cy + r * (s1 - k * c1),
                cx + r * c1, cy + r * s1,
            )

    def band(self, x1, y1, x2, y2):
        """A straight stroke with round ends."""
        s, h = self.s, self.t / 2
        x1, y1, x2, y2 = x1 * s, y1 * s, x2 * s, y2 * s
        a = math.atan2(y2 - y1, x2 - x1)
        n = a - math.pi / 2
        self._move(x1 + h * math.cos(n), y1 + h * math.sin(n))
        self._line(x2 + h * math.cos(n), y2 + h * math.sin(n))
        self._arc(x2, y2, h, n, n + math.pi)
        self._line(x1 + h * math.cos(n + math.pi), y1 + h * math.sin(n + math.pi))
        self._arc(x1, y1, h, n + math.pi, n + 2 * math.pi)
        self.out.append("Z")

    def bend(self, cx, cy, r, a0, a1):
        """A circular stroke from a0 to a1 degrees, clockwise on the screen, with round ends."""
        s, h = self.s, self.t / 2
        cx, cy, r = cx * s, cy * s, r * s
        a0, a1 = math.radians(a0), math.radians(a1)
        self._move(cx + (r + h) * math.cos(a0), cy + (r + h) * math.sin(a0))
        self._arc(cx, cy, r + h, a0, a1)
        ex, ey = cx + r * math.cos(a1), cy + r * math.sin(a1)
        self._arc(ex, ey, h, a1, a1 + math.pi)
        self._arc(cx, cy, r - h, a1, a0)
        bx, by = cx + r * math.cos(a0), cy + r * math.sin(a0)
        self._arc(bx, by, h, a0 + math.pi, a0 + 2 * math.pi)
        self.out.append("Z")

    def box(self, x, y, w, h, r, inward=False):
        """A rounded rectangle, solid; `inward` winds it the other way, which makes a hole."""
        s = self.s
        x, y, w, h, r = x * s, y * s, w * s, h * s, r * s
        k = r * (1 - KAPPA)
        x2, y2 = x + w, y + h
        if not inward:
            self._move(x + r, y)
            self._line(x2 - r, y)
            self._cubic(x2 - k, y, x2, y + k, x2, y + r)
            self._line(x2, y2 - r)
            self._cubic(x2, y2 - k, x2 - k, y2, x2 - r, y2)
            self._line(x + r, y2)
            self._cubic(x + k, y2, x, y2 - k, x, y2 - r)
            self._line(x, y + r)
            self._cubic(x, y + k, x + k, y, x + r, y)
        else:
            self._move(x + r, y)
            self._cubic(x + k, y, x, y + k, x, y + r)
            self._line(x, y2 - r)
            self._cubic(x, y2 - k, x + k, y2, x + r, y2)
            self._line(x2 - r, y2)
            self._cubic(x2 - k, y2, x2, y2 - k, x2, y2 - r)
            self._line(x2, y + r)
            self._cubic(x2, y + k, x2 - k, y, x2 - r, y)
        self.out.append("Z")

    def ring(self, x, y, w, h, r):
        """A rounded rectangle's outline, the stroke inside the box."""
        u = self.t / self.s
        self.box(x, y, w, h, r)
        self.box(x + u, y + u, w - 2 * u, h - 2 * u, max(r - u, 0.25), inward=True)

    def curve(self, p0, p1, p2, p3, steps=10):
        """A stroke along a cubic, as short straight ones whose round ends join them."""
        def at(t):
            u = 1 - t
            return [u**3 * a + 3 * u * u * t * b + 3 * u * t * t * c + t**3 * d
                    for a, b, c, d in zip(p0, p1, p2, p3)]

        for i in range(steps):
            self.band(*at(i / steps), *at((i + 1) / steps))

    def disc(self, cx, cy, r):
        self.box(cx - r, cy - r, 2 * r, 2 * r, r)


def signature_layer(grid):
    """A sheet with a signature on it, lying on a second sheet."""
    p = Pen(grid)
    # The back sheet, of which its left and lower edges show.
    p.band(3, 7, 3, 15)
    p.bend(5, 15, 2, 90, 180)
    p.band(5, 17, 13, 17)
    p.ring(5.5, 2.5, 12, 12, 2)
    # A hand-written stroke: a tall loop and a tail, over the line it is signed on.
    p.curve((7.5, 10), (12, 8), (12, 4), (10.5, 4.5))
    p.curve((10.5, 4.5), (8.5, 5.5), (9, 11.5), (11, 11))
    p.curve((11, 11), (12.5, 10.5), (13, 8.5), (15.5, 9.5))
    p.band(8, 12.5, 15, 12.5)
    return p.data(), ""


def wavy_underline(grid):
    """A line of words over a wave."""
    p = Pen(grid)
    p.box(4, 4, 12, 2.5, 1.25)
    p.box(4, 8.5, 8, 2.5, 1.25)
    points = [(3, 15.5), (5, 14), (7, 16.5), (9, 14), (11, 16.5), (13, 14), (15, 16.5), (17, 15)]
    for (x1, y1), (x2, y2) in zip(points, points[1:]):
        p.band(x1, y1, x2, y2)
    return p.data(), ""


def stamp(grid):
    """A rubber stamp: its knob, its neck, its plate and the line it leaves."""
    p = Pen(grid)
    p.bend(10, 5.5, 2.75, 140, 400)
    p.band(7.9, 7.3, 8.5, 11)
    p.band(12.1, 7.3, 11.5, 11)
    p.ring(3.5, 11, 13, 4, 1.5)
    p.band(4.5, 17.5, 15.5, 17.5)
    return p.data(), ""


def redact(grid):
    """Lines of words, one of them struck under a solid bar, which is the destructive part."""
    p = Pen(grid)
    p.band(3.5, 4.5, 16.5, 4.5)
    p.band(3.5, 15.5, 12.5, 15.5)
    red = Pen(grid)
    red.box(2.5, 7.5, 15, 5, 1)
    return p.data(), red.data()


def mark_every_page(grid):
    """Two pages, one before the other, the front one with a slanted mark across it."""
    p = Pen(grid)
    p.band(3, 6, 3, 15.5)
    p.bend(5, 15.5, 2, 90, 180)
    p.band(5, 17.5, 11.5, 17.5)
    p.ring(5.5, 2.5, 11.5, 13, 1.5)
    # The mark: a slanted frame, as a word stamped across a page stands in one.
    corners = [(7.2, 9.9), (13.4, 5.5), (15.3, 8.1), (9.1, 12.5)]
    for a, b in zip(corners, corners[1:] + corners[:1]):
        p.band(*a, *b)
    return p.data(), ""


def remove_attached_file(grid):
    """A paper clip with a small disc bearing a minus, as the family's own removals carry a badge."""
    p = Pen(grid)
    p.band(4, 7, 4, 13)
    p.bend(7.5, 13, 3.5, 0, 180)
    p.band(11, 13, 11, 5)
    p.bend(9, 5, 2, 180, 360)
    p.band(7, 5, 7, 12)
    p.bend(7.75, 12, 0.75, 0, 180)
    p.band(8.5, 12, 8.5, 7)
    p.disc(14.5, 14.5, 4)
    # The minus is a hole in the disc.
    p.box(12.5, 13.9, 4, 1.2, 0.6, inward=True)
    return p.data(), ""


DRAWINGS = {
    "Signature Layer": signature_layer,
    "Wavy Underline": wavy_underline,
    "Stamp": stamp,
    "Redact…": redact,
    "Mark Every Page…": mark_every_page,
    "Remove an Attached File…": remove_attached_file,
}
