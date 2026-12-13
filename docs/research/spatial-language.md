# How people describe where things are: relations, spacing, orientation, viewpoint

Research for the prose compiler (`tracer-lang`) and the solver
(`tracer-scene/src/relation.rs`, `solve.rs`). Sources are listed in
`CREDITS.md` §4. Numbers marked *proposed* have no source and are tuned by
looking at renders.

## Findings

**One preposition, many senses, chosen by what the objects are like.**
WordsEye (Coyne, Sproat & Hirschberg 2010) resolves "X prep Y" by hand-written
rules over tags on each object: base, top / side / bottom / front / back
surface, cup (hollow, open above), enclosure, canopy (space under), stem,
opening, wall-item, ceiling-item, flexible, and a forward and upright axis.
- *on*: on a top (vase on table), on a wall (postcard on fridge), on a ceiling
  (fan), pattern on (plaid on shirt), ring on pole (bracelet on wrist), hanging
  on (towel on rod), on a vehicle, on a region ("on the left side of").
- *in*: in a cup (cherries in bowl), enclosed (bird in cage), in an area (tree
  in yard), embedded (pole in ground, boat in water), stem in cup (flower in
  vase), in a grip, member of an arrangement (plate in a stack), in a picture.
- *under*: under a canopy (under a chair) or under a base (rug under table).
- *next to* puts the figure on the ground or in the air as it normally is (a
  dog, a mosquito). The figure is normally the smaller, movable thing.
- Fit is checked: "enclosed in" needs the figure to fit.
- Defaults are marked tentative and give way to anything said.

**Relations from bounding boxes** (Chang, Savva & Manning 2014): inside = the
share of A's volume in B; left_of = beyond B's left edge (left_side = left of
B's center); near = distance under a threshold scaled by B's largest extent;
faces = cosine of A's front with the direction to B. Unknown objects rest on
an upward-facing surface; support runs floor → table → plate → cake. People's
"above" was stricter than the box test: directly above, not above and aside.

**Rules only** (Platonov & Schubert 2018): distance scaled by the two sizes
(1 when touching); walls and rods measure to their plane or axis; directions
are cones; *on* includes touching a larger upright surface off the ground
(picture on wall) and a working part (book on a bookshelf is on a shelf);
*near* is stronger when B is A's closest neighbor.

**Angle matters, distance does not** (Gapp 1995): ratings of right / left /
front / behind / above / below fall linearly from 1 at 0° to 0 at 90°;
distance had no effect; measure from the nearest edge of the reference, so a
wider reference widens the region; "right and behind" peaks at 45°; "exactly",
"just" narrow the region.

**Function as well as geometry** (Coventry et al. 2001): *over/under* follow
function (the umbrella keeps the rain off), *above/below* geometry; *in* is
functional containment (a pear heaped above a bowl's rim is in the bowl); the
noun matters (dish vs plate); facing something to use it favors its own
front for "in front of".

**Near has no absolute distance**: every source scales it by object size and
by the other objects' distances (Carlson & Covey 2005; Hund & Plumert 2007).

**Fronts.** A front comes from the side people use or meet (TV, oven, house),
the direction of motion (car, animal), the face (people, animals), or where a
user faces (a chair's front is where the sitter looks). Trees, balls, bottles,
vases, round tables, rocks and lamps have none.

**Frames of reference** (Beller et al. 2015): for things without a front,
English speakers mostly reflect the viewer: "in front of the ball" is between
viewer and ball, "behind" beyond it, left and right the viewer's. Even for
things with a front, the viewer's frame dominates; facing something to use it
raises the intrinsic frame.

**How describers order a layout** (National Park Service audio description,
DCMP, Cooper Hewitt): general first, then details, in a steady order (left to
right, top to bottom, clockwise); foreground, then distance, then sky; "towards
us" for the viewer; clock positions; sizes by familiar objects; "to his left,
our right".

**Shot vocabulary** (film guides): extreme wide, wide, full, medium (waist up),
close-up (face), extreme close-up; eye level, low angle (looking up), high angle
(looking down), overhead / bird's-eye, Dutch tilt (rolled horizon).

## Phrasings to cover

Support and contact: on, on top of, on (a wall), hanging from, against, leaning
against, resting on, stacked on, draped over, stuck to. Containment: in, inside,
in (embedded: "a post in the ground"), in (stem: "flowers in a vase"), full of,
in (an area: "a tree in the yard"), among. Vertical: above, over, under,
beneath, below, at the foot of, overhead. Horizontal: next to, beside, by, near,
close to, to the left / right of, on the left (a region of the scene), in front
of, behind, between, across from, opposite, around, along, across, at ("at the
piano"), in the corner / middle of, at the edge of, far from. Measured and
hedged: "2 feet behind", "just behind", "right next to", "directly above",
"behind and to the right of", "at 9 o'clock". Spacing: touching, flush with,
side by side, a little apart, evenly spaced, in a row, in a circle, in a stack /
pile, scattered, clustered, back to back, face to face, lined up against, in
rows. Orientation: upright, lying, on its side / back / end, upside down,
tilted, crooked, facing, turned toward / away, at an angle, diagonal, N degrees,
parallel / perpendicular to, pointing at. Viewpoint: in the foreground /
background, in the distance, closest to us, seen from above, from a low angle,
a close-up of, at eye level, looking down on, a wide shot.

In image annotations *on* is by far the most frequent relation, then behind,
next to, under (Visual Genome); crowd keywords ran on, near, next, behind,
front, left, right, above, below, under, top, inside, beside, adjacent, opposite.

## Geometry for each relation

F is the figure, G the ground, s(X) the largest horizontal extent.

- **Defaults**: a thing with no relation rests on the floor, or on its typical
  support; a measure said overrides every default; a figure larger than its
  ground is reported; a thing that does not fit is reported, not resized.
- **on (a top)**: F's base touches G's top, its center over G's top face.
- **on (a wall or ceiling)**: back against the surface; wall items at eye level
  (about 1.5 m, *proposed*).
- **in**: by G's kind: a cup (F on the inside bottom, may stand above the rim),
  an enclosure (fully inside), a stem in a cup, a mass or ground (embedded about
  a third, or to the waterline), an area (on G within its outline).
- **under**: G with a canopy: on the floor within G's footprint; a flat F (rug):
  under G's base and beyond it; else directly below.
- **above / over**: F's bottom above G's top, F's center within G's footprint,
  gap 0.25–0.5 × G's height (*proposed*); *over* may cover or span.
- **left / right / in front / behind**: a cone measured from G's nearest edge,
  acceptable to ±45°, placed on the axis; "directly", "exactly": ±10°;
  compounds at 45°; gap 0.25–0.5 × s(F) (*proposed*), on G's support.
- **next to / beside / by**: left or right only, gap ≤ 0.25 × the smaller width,
  same support; with no side said, the freer side, chosen deterministically.
- **near**: any direction, within about s(G), and nearer than unrelated things.
- **against**: touching G's side; "leaning" adds 15–20° of tilt (*proposed*).
- **between A and B**: on the segment, at its middle; move A and B apart if F
  does not fit. **around**: a ring just outside G, each facing G, evenly spaced.
  **along**: a line beside G's long axis. **across from**: on G's front axis,
  facing it, 1–2 × s(G) away. **at**: before G's working side, facing it.
- **Frames**: left and right are the camera's, except "his left" for a person
  or animal; "in front of" a thing with a front is its front, else the side
  toward the camera; a switch is honored when said ("to its left", "north of");
  the reading chosen is reported when the two differ.
- **Spacing** (*proposed*): touching / flush 0; side by side ≤ 0.1 s; a little
  apart 0.25–0.5 s; apart about 1 s; far apart ≥ 3 s; in a row 0.25 s; in a
  circle about 0.5 s of arc between, facing in; scattered and clustered from
  the seeded random generator.
- **Orientation**: upright +y; on its side a 90° roll onto its largest stable
  face; on its back a 90° pitch; on end, longest axis vertical; upside down
  180°; tilted 10–15°; at an angle 45° (30° "slightly"); facing X, yaw so the
  front points at X; parallel / perpendicular 0° / 90°.
- **Camera**: by default a three-quarter view framing everything; eye level
  1.6 m; low angle 0.3 m looking up; high angle 30–45° down; overhead 90° down;
  Dutch roll 15–25°; shot sizes frame the subject (close-up the head, medium
  waist up, wide the body at about a third of the frame); foreground, middle
  ground and background are the near, middle and far thirds of the depth.

## What this means for tracer

- Relations are kept as relations and solved (already so); the solver gains
  senses chosen by what the ground is like (a top, a wall, a cup, a canopy),
  which the concept library (concepts.md) supplies as tags on each concept.
- Directions are cones from the nearest edge, not points; hedges narrow them.
- Distances are in object sizes, never absolute, unless a measure is said.
- The viewer's frame is the default; a concept's front is used for "facing"
  and for "in front of" only where it has one.
- The report names every default taken and every frame chosen.
