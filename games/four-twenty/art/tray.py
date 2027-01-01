"""420's tray, built with zizi3d: `npm run pieces -- four-twenty`.

A round tin one, as drinks are served on, with a brass lip. Dice are thrown in the square
that just fits in it: `Area::Tray` in `src/lib.rs`. What's printed on its floor is
`floor.jpg`, a picture of `floor.html`.

Drawn in centimetres and built in metres, Z up, the first player's side at the front.
"""

import math
from pathlib import Path

from zizi3d import Model
from zizi3d import geometry as g
from zizi3d import materials as m

CM = 0.01

# The floor's radius, and how far the wall leans out on its way up.
FLOOR = 9.2
LEAN = 0.35
HIGH = 1.1
THICK = 0.14
LIP = 0.2

PRINT = m.image("print", Path(__file__).parent / "floor.jpg", face="top", roughness=0.5)
LACQUER = m.custom("lacquer", "#6B161B", roughness=0.35)
BRASS = m.custom("brass", "#C79A3F", roughness=0.3)


def build() -> Model:
    tray = Model("tray")
    # As thin as it can be: the dice lie on the table, as far as they know.
    floor = tray.add(g.cylinder(FLOOR * CM, 0.05 * CM, bevel=0, segments=96, material=PRINT, name="floor"))
    section = [(FLOOR - 0.05, 0.0), (FLOOR + THICK, 0.0), (FLOOR + LEAN + THICK, HIGH), (FLOOR + LEAN, HIGH)]
    wall = tray.add(
        g.lathe([(r * CM, z * CM) for r, z in section], closed=True, bevel=0, segments=96, material=LACQUER, name="wall")
    )
    wall.embed_in(floor)
    middle = (FLOOR + LEAN + THICK / 2, HIGH)
    ring = [
        ((middle[0] + LIP * math.cos(a)) * CM, (middle[1] + LIP * math.sin(a)) * CM)
        for a in (math.radians(30 * i) for i in range(12))
    ]
    lip = tray.add(g.lathe(ring, closed=True, bevel=0, segments=96, material=BRASS, name="lip"))
    lip.move_to(0, 0, (HIGH - LIP) * CM)
    lip.embed_in(wall)
    return tray
