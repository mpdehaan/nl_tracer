# How people describe size, proportion, shape, pattern and parts

Research for the prose compiler (`tracer-lang/src/prose/size.rs`,
`patterns.rs`) and the concept library (`concepts.md`). Sources are listed in
`CREDITS.md` §4. Numbers marked *proposed* have no source and are tuned by
looking at renders.

## Findings

**Three kinds of size word** (Mitchell, van Deemter & Reiter 2011; 60 people
describing photographed sponges, books, boards and brownies):
- Overall words (big, large, small) scale every side. People use them when
  both sides differ the same way (66% of answers), and more the nearer the
  thing is to square.
- Side words (tall, wide, thin) name one side. People use them when the sides
  differ in opposite ways (71%); a single side word names the side that
  differs more. Height words are preferred to width words.
- long, thin, thick, narrow and skinny follow proportion, not a fixed side:
  the thing's own longest or thinnest extent.
- "a little" was a 10% difference; a 25% wider board was "slightly wider".

**Which side each word names** (Bierwisch & Lang, Lang, Dirven & Taylor, from
prior knowledge; consistent with Mitchell et al.):

| Word | Side |
| --- | --- |
| long / short | the longest side, unless it is upright (a tower is tall, not long) |
| tall | upright, when upright is the longest side and the thing stands |
| high | upright extent, longest or not; also how high the top is ("a high shelf") |
| wide / narrow, broad | across the view, or across the longest side (a road, a ribbon) |
| deep / shallow | down into a container; front to back for shelves and sofas |
| thick / thin | the thinnest side of a slab or the diameter of a rod |
| flat | one side far thinner than the others |
| squat, stubby, stocky | low height to width (proportion words) |
| slender, slim, lanky | long to thin (proportion words) |

Turning ("upright", "on its end", "lying", "on its side") renames a plain
solid's sides (a board stood up becomes tall); things with their own top (a
book, a cupboard, a person) keep their names when tipped.

**Comparisons.** "Three times taller than" means the same as "three times as
tall as" in ordinary use (the 4× reading is a minority view). "N times bigger"
with no side is ambiguous; everyday "size" usually means each side. Degree
words multiply on a stable scale in a fixed order (Cliff 1959), grouped as
diminishers (slightly, a bit), compromisers (somewhat, rather), boosters
(very, much, far) and maximizers (extremely) (Quirk et al. 1985). No study maps
them to physical ratios.

**Typical sizes are logarithmic.** People share stable sizes for named things;
their ranking follows the log of physical size (Konkle & Oliva 2011). Norms
for 1,854 concepts carry a size and a range (a ball varies, a soccer ball does
not), anchored on familiar things: grain of sand, marble, egg, grapefruit,
microwave oven, washing machine, king-size bed, ambulance (THINGSplus 2024).
"A big mouse" is big for a mouse; another mouse in the scene is the measure.

**Shapes as parts with four choices** (Biederman's geons): cross-section round
or straight; axis straight or curved; profile constant, tapered, bulging or
waisted; ends cut, pointed or rounded. These are the everyday words
cylindrical, boxy, bent, tapered, bulging, pinched, blunt, pointed, rounded.
Parts join on top, end to end, or at the side (a handle on the side makes a
mug, on top a pail).

**Parts.** At the level of "table" and "chair", about two thirds of what
people list are parts (Tversky & Hemenway 1984): table: legs, top; chair:
legs, seat, back, arms, cushion; lamp: bulb, shade, cord, switch, base. The
test is "has a". People mix "made of" for material and for parts; counts fold
into the part ("four legs"). Describers of built things name domain parts, not
primitives (the same circle is a knob on a dresser, a wheel on a car; Wong et
al. 2022). Larger things are mentioned first and region words lead, but
speakers change order freely (Clarke, Elsner & Rohde 2015): never rely on
order. Crowd descriptions of furniture (Text2Shape) run whole and overall
shape first, then top or seat, then legs, then details.

## Phrasings to cover

Size: "a big box", "a tall vase", "taller fatter book", "2 m tall", "a
six-foot-long table", "a height of 2 m", "2 by 4 by 8", "2 m wide, 1 m deep and
3 m high", "5 foot 3", "about / nearly / just under 2 m", "2 to 3 m tall",
"knee-high", "waist-high", "a hand's width", "three stories tall", "king-size",
"life-size", "miniature". Comparison: "taller than the chair", "slightly / much
/ way bigger", "taller by a head", "twice as tall as", "three times taller
than", "twice the size of", "half the height of", "half as tall as", "20%
bigger", "as tall as the door", "level with", "as wide as it is tall", "the
biggest of the three", "too big for the table", "the length of two cubes end to
end", "on the small side", "smallish". By likeness: "the size of a
grapefruit", "no bigger than a coin", "fist-sized", "as thick as a finger", "a
toy car", "a giant chair". Shape: round, square, rectangular, oval; cube,
cylinder, cone, ring, slab, rod, tube; "U-shaped", "L-shaped", "shaped like a
pear", "boxy", "roundish", squat, slender, elongated; tapered, flared, "bulging
in the middle"; rounded corners, pointed, blunt, beveled; curved, arched,
domed, twisted, wavy; hollow, solid, open-topped; lopsided; "half a sphere".
Patterns and arrangements: striped, checkered, polka-dotted, plaid, zigzag;
"with red and white stripes", "vertical stripes", "thin stripes", "alternating
black and white squares", "three rows of four", "a row / stack / ring of",
"evenly spaced around the rim", "dotted with", "every other one". Parts: "a
table with four legs", "it has four legs", "a four-legged table", "made of
wood", "made of boxes and cylinders", "the legs are short", fragment lists
("brown, rectangular, four legs"), "a leg at each corner", "two drawers on each
side", "a pair of handles", "attached to", "mounted on", "supported by two
legs", "the top of the back", "legs that curve out", "four legs slightly
shorter", "no armrest", "put a small cube on top, then a cylinder on each
side", "a cylinder for the head", "each leg is", "on either side", "at both
ends", "two tiers", "a glass top with an iron base"; part nouns top, base,
side, back, front, leg, arm, seat, handle, lid, neck, body, head, foot, rim,
edge, corner, shelf, drawer, knob, shade, stem, spout, wheel.

## What this means for tracer

1. Size words fall into three tables: overall (every side), side (one side),
   proportion (a ratio at about the same volume).
2. long, thick and thin resolve against the thing's own longest or thinnest
   side; tall and high against upright; wide across the view or across the
   longest side; deep needs a per-concept choice (down into, or front to
   back), as does whether a thing keeps its own top when turned.
3. Turning words rotate a plain solid and rename its sides.
4. A bare size word compares with things of the same noun in the scene, else
   with the concept's typical size, kept as a log-scale center and range.
5. "N times as X as", "N times X-er than" and "N times the X of" all mean ×N;
   "half", "a third" are fractions; "X-er by N" adds; a bare "N times bigger"
   scales each side, and the report says so.
6. Degree words (*proposed*, no human norm exists): slightly 1.1–1.15,
   somewhat 1.25, a bare comparative 1.3–1.5, much 2, vastly 3+; small
   0.6–0.7, big 1.4–1.5, tiny 0.3, huge 2.5–3 of the typical size.
7. Size by likeness uses a hand-written table of reference things (pea,
   marble, coin, golf ball, egg, fist, grapefruit, football, shoebox,
   microwave oven, washing machine, door, person, car, bus, house), sizes
   written by hand, not copied from a dataset.
8. Shape words map to the four geon choices; "X-shaped", "shaped like X" and
   "X-like" resolve X through the concept table.
9. "with", "has", a part as subject and fragment lists all attach a part to
   the last whole; "made of" splits by whether its object is a material or
   parts; distributive phrases (each corner, either side, both ends, around
   the rim, evenly spaced) are one closed table of layouts.
