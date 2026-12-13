# tracer scene language

The scene language has **three levels of specificity**, and one file can mix them,
even for the same object:

| Level | Example | Who it's for |
|---|---|---|
| **Prose** | `scene: A boy opens a metal mailbox on a wet street at dusk.` | describing, sketching |
| **Phrases** | `is: a brushed copper torus` | quick, readable precision |
| **Exact keys** | `roughness: 0.3`, `rotate: {yaw: 30}`, `ior: 1.52` | full control, no language needed |

Everything resolves to the same semantic scene graph. Precedence, highest first:

1. exact keys
2. phrases
3. prose
4. concept defaults (what a "mailbox" normally is)
5. scene-type defaults (what an "office" normally contains)

A later statement at the same level wins and produces a warning. Anything below
exact keys that the system fills in shows in the report.

The goal is that **a person never has to use the language.** The built-in concept
library and the exact keys together can express everything. The language
adds convenience on top and is never required.

This document is the target. The **Status** column says what works today.
Reference points: POV-Ray's scene language (feature inventory taken from its
keyword table, `source/parser/reservedwords.cpp`) and its standard include
library (`colors.inc`, `metals.inc`, `woods.inc`, `glass.inc`, `stones.inc`,
`skies.inc`, `shapes.inc`…). We take the coverage and make it more usable:
named and semantic, with units, and with a concept library in place of `#include`.

---

## 1. Objects

```yaml
objects:
  - a small red glass sphere                 # a bare phrase is fine
  - name: lamp
    is: a brass desk lamp                    # concept + material, from a phrase
    on: desk                                 # relation (see §4)
    rotate: { yaw: -30 }                     # exact key refines it
    parts:
      shade: { color: dark green, roughness: 0.4 }
```

| Key | Meaning | Status |
|---|---|---|
| `name` | how other parts of the file refer to it | ✅ |
| `is` | phrase: concept or shape, size word, colors, materials, finishes | ✅ partial |
| `shape` / `concept` | exact shape or concept name | ✅ shape / M6 concepts |
| `at` | position of the object's **anchor** (default: center; on-ground objects: base) | ✅ |
| `size`, `width`/`height`/`depth`, `radius`, `diameter` | dimensions with units | ✅ |
| `rotate`, `facing`, `scale` | see §3 | ✅ (`transform` lists: M4) |
| material keys | see §5 | ✅ partial |
| `parts` | override named parts of a concept (`door`, `flag`, `shade`) | M6 |
| `state` | concept states: `open`, `lit`, `broken`, `wet` | M6 |
| `hidden_from` | `camera`, `shadows`, `reflections` (POV `no_image`/`no_shadow`/`no_reflection`) | M4 |

### Primitive shapes

POV-Ray coverage, renamed for readability:

| Shape | Parameters | POV-Ray | Status |
|---|---|---|---|
| `sphere` | diameter/radius | sphere | ✅ |
| `box` / `cube` | size | box | ✅ |
| `prism` | width, height, depth; `sides: n` for n-gon extrusions | prism | ✅ |
| `cylinder`, `cone`, `capsule`, `disc` | radius, height, `top_diameter` | cylinder, cone, disc | ✅ (`ring`: use a torus or a difference) |
| `torus` | size (outer diameter), `tube` thickness | torus | ✅ |
| `rounded box` | size, `corner_radius` | superellipsoid / shapes.inc | ✅ |
| `superellipsoid` | exponents | superellipsoid | M6 |
| `lathe` | profile points, revolved | lathe, sor | M6 |
| `extrude` | 2D outline + depth (+ bevel) | prism, linear_sweep | M6 |
| `sweep` | path + radius (tubes, cables, tentacles) | sphere_sweep | M6 |
| `heightfield` | procedural pattern, size, height | height_field | M6 |
| `blob` | metaballs with strength | blob | M6 |
| `sdf` | named SDF ops (smooth union, twist, bend, round) | isosurface | M6 |
| `mesh` | inline vertices/faces only (no downloaded files) | mesh, mesh2 | M6 |
| `text` | `text: OPEN`, `height` (cap height), `thickness` (tube diameter); a single-stroke font written in code (A–Z, 0–9, `- . ! '`), drawn as tubes, so `is: red neon` makes a neon sign | text | ✅ stroke font as tubes; outline fonts M6 |
| `path` | bent tube along points: `path: [[x, y], …]` (or `[x, y, z]`), `closed: true`, `corner_radius` bends each corner into an arc, `thickness` | sphere_sweep | ✅ |
| `pyramid` | base size, height, `sides: n` | (prism, cone) | ✅ |
| Platonic solids | `tetrahedron`, `octahedron`, `dodecahedron`, `icosahedron` (fitted to `size`) | shapes.inc | ✅ |
| `hypercube` / `tesseract` | 4D cube projected to 3D, drawn as edges; `angle_4d` (default 10°) | — | ✅ |
| `plane` / `ground` | infinite | plane | ✅ ground |
| `wall` | a box, 4 × 2.5 × 0.2 m unless sized | — | ✅ (simple concept) |
| `puddle` | a thin oval of rippled water on the ground, 1.5 m unless sized; `size: [w, 0, d]` makes an oval | — | ✅ (irregular edges M4) |
| `outline` | `around: <object>` fits a rounded rectangle around that object's invisible bounding rectangle, on its front plane, and moves with it; `margin`, `corner_radius`, `thickness`. Hand-written `path:` stays available for custom curves and polygons | — | ✅ |

### Construction: solid, hollow, edges

Any shape can be built in several ways, and each part can have its own material:

```yaml
  - name: neon cube
    is: a hollow glass cube         # "hollow" → a shell
    thickness: 1 cm                 # shell wall
    size: 1 m
    edges:                          # adds rods along every edge
      thickness: 2 cm
      materials: [red neon, green neon, blue neon]   # cycles over the 12 edges
  - a wireframe dodecahedron made of brass   # edges only
  - is: a glowing hypercube, edges only
```

`solid` (default), `hollow` (with `thickness`), `wireframe` or `edges only`,
and `edges:` added to a solid or hollow shape. Edges come from the shape's
geometry, so they work for boxes, cubes, prisms, pyramids and the Platonic solids. Per-face materials come later (M6). Status: ✅

### Combining shapes (CSG)

```yaml
  - name: bowl
    difference:
      - { is: sphere, diameter: 30 cm }
      - { is: sphere, diameter: 27 cm, at: [0, 2 cm, 0] }
      - { is: box, size: [40 cm, 20 cm, 40 cm], at: [0, 10 cm, 0] }
    is: glazed blue ceramic
```

`union` (or `merge`), `difference`, `intersection`, and `blend` (a smooth
union, with `blend_radius`). Parts are positioned relative to the combined
object. The first part of a `difference` is the one cut. Status: ✅ (built as
distance fields, so unions have no internal surfaces).

### Groups

`group:` (or `parts:`) holds objects that move, turn and scale together. Child
positions are relative to the group; `[x, z]` rests a child on the group's
floor, and the group itself rests on the ground by its lowest point. Children
inherit the group's material unless they set their own. Status: ✅

---

## 2. Units, numbers and positions

- Lengths: `2`, `2 m`, `30cm`, `3 ft`, `6 in`, `three feet`. ✅
- Angles: `30`, `30°`, `30 deg`, `a quarter turn`. ✅ partial
- Points: `[x, y, z]`; `[x, z]` = resting on the ground; `{x:, y:, z:}`. ✅
- Directions: `north`/`south`/`east`/`west` (−z is north), `up`, `down`,
  `toward camera`, `away from camera`, `left`/`right` (camera-relative).
  ✅ for `facing:` (compass directions, `camera`, an object, a point); the rest M2
- Coordinates are meters, y-up, right-handed, unless the file says
  `units: feet` at the top. M2

---

## 2a. Size and scaling

Size can be said in every way people say it, and all forms end up as
dimensions in meters:

| Form | Example | Status |
|---|---|---|
| exact dimensions | `size: [2 ft, 1 ft, 3 ft]`, `diameter: 30 cm`, `height: 1.8 m` | ✅ |
| one dimension, keep proportions | `height: 2 m` on a concept with a typical shape | M6 |
| size words, **relative to the concept's typical size** | tiny, small, little, medium, large, big, huge, giant | ✅ for shapes; a "large apple" is large *for an apple* (M6) |
| proportion words | tall, short, wide, narrow, thin, thick, flat, long, squat, slender | M2 |
| comparisons | "twice as big as the cube", "half the height of the table", "as tall as the door", "slightly larger than the mug" | M2 |
| familiar references | "the size of a basketball", "fist-sized", "knee-high", "room-sized" | M2 |
| scale factor | `scale: 2`, `scale: [1, 2, 1]`, "scaled up three times", "stretched vertically" | M1.5 |
| scene scale | `units: feet`; "a miniature village" or "a giant's table" scales a whole group | M2 |

`size` is the object's own dimensions. `scale` multiplies on top of that and
also scales a group's or combined shape's parts and spacing. For concepts,
**proportions are kept** unless several dimensions are given. Asking for
"a tall thin vase" changes the vase's parameters, not just a stretch, so
handles and rims keep their thickness.

## 3. Orientation and transforms

Three axes, named the way people talk about them:

```yaml
rotate: { yaw: 30, pitch: -10, roll: 5 }   # degrees
```

- **yaw** turns about the vertical axis. Positive turns left, counter-clockwise seen from above.
- **pitch** tips the front up or down. Positive is nose up.
- **roll** tilts about the forward axis. Positive tilts right side down.
- Applied as roll, then pitch, then yaw, about the object's anchor, so each
  angle means what its name says regardless of the others.

Alternatives that resolve to the same thing:

| Form | Meaning |
|---|---|
| `rotate: [x, y, z]` | degrees about the world X, Y, Z axes, in that order (POV-Ray style) |
| `facing: camera` / `facing: door` / `facing: north` / `facing: [x, y, z]` | yaw (and pitch with `look`) so the object's front points at it |
| `tilted: 15` | roll shorthand |
| `upside down`, `on its side`, `leaning against the wall` | phrases → transforms + relations |
| `scale: 2` / `scale: [1, 2, 1]` | uniform or per-axis |
| `transform: [ {rotate: …}, {move: …}, {scale: …} ]` | an explicit ordered list, when order matters |

Every concept defines its **front** (the side facing +z by default) and its
**anchor** (a sphere: center; a chair: floor contact; a lamp: base; a picture:
center of its back). That is why `facing` and `on` work without numbers.
Status: ✅ `rotate` (map or `[x, y, z]`), `yaw`/`pitch`/`roll` keys, `scale`,
`facing`, "upside down", "on its side". M2 for the other phrases; M4 for
`transform` lists; M6 for anchors other than the center.

---

## 4. Relations (structured form of prepositions)

The prose parser produces these, and they can be written directly:

```yaml
  - name: mug
    on: desk                         # rests on top, anchor on the surface
    left_of: { object: keyboard, by: 10 cm }
  - name: yellow cube
    on: { object: blue block, at: front }   # a place on the top
  - name: beam
    on: [left post, right post]      # across several, on the highest
  - name: cube
    above: { object: water, by: 3 ft }
  - name: card
    held_by: boy.right_hand          # attaches to a part
```

`on` (✅: rests on the named thing's top, or across several things' tops on
the highest; centered unless `at:` names a place on the top: `middle`,
`front`, `back`, `left`, `right`, `front left`, `front right`, `back left`,
`back right` (flush with those edges), or `front third`, `back third`, `left
third`, `right third`), `under`, `above`/`below` (`by:` a distance),
`in`/`inside`, `left_of`/`right_of` (camera-relative unless `relative_to:`
says otherwise; parts of a group use the group's own front, +z),
`in_front_of`/`behind` (✅ these four: the thing rests on the floor, or on
its support, beside the other, centered on it, `by:` apart; with no `by:`,
touching for parts of one thing or things resting on the same support,
otherwise a quarter of the narrower one's width; moved farther until it cuts
into nothing; a grid's name covers all its cells). ✅ Things may name ones
described later: each is placed after what it rests on or stands beside,
and relations that go in a circle are reported.
`next_to`/`near`, `between: [a, b]`, `around: {object:, count:, radius:}`,
`against` (touching a wall), `attached_to`/`held_by` (parts), `intersecting`,
`facing`, `stacked_on`. Solved as constraints (M2): hard ones first, then soft
ones like `near`, then defaults. Conflicts are reported.

### Repetition (instead of POV-Ray loops)

```yaml
  - grid: { rows: 5, columns: 5, spacing: 1 m }
    of: a small sphere
    color: [red, blue]               # alternates; a list cycles
  - around: { object: table, count: 6, radius: 1.2 m }
    of: a wooden chair
    facing: table
  - scatter: { count: 200, over: lawn, seed: 3, min_distance: 30 cm }
    of: [a daisy, a dandelion]       # random from the list, deterministic
```

`row`, `grid`, `around` (circle), `along: path`, `stack`, `scatter` (Poisson disk
over a surface). Each instance can vary through lists, ranges (`size: 20cm..40cm`)
or `jitter`. Status: `grid` ✅ (rows run back to front, columns left to right,
centered on `at`; a `color` list alternates like a checkerboard; `cells:
{ "3,3": { is: gold, scale: 2 } }` changes single cells, which are named
"sphere[3,3]"; given only `size` or only `spacing`, the other follows, spacing
2.5 times the size; given neither, 1 m apart and 0.4 m across); the rest M2.

### Prose

Prose in `scene:` and `details:` is compiled into exactly these keys;
`tracer compile` prints the whole file as exact keys, and `tracer explain`
prints what each sentence became. `camera:` and `ground:`
win over prose that says otherwise. Sentences not understood are reported
whole. Reading works on meaning, not sentence shapes: word order, tense,
voice, wordiness, typos and note-style lines all read the same (each typo
correction is reported). Status: example 01 in 80 phrasings ✅
(`examples/fuzziness/01_grid_spheres/`). Sizes compared ✅: "50% larger",
"twice as large as", "smaller than the gold ball by a third", "1/3 to 1/2 as
large as", "the size of"; vague ones ("larger", "much larger") are guesses,
made only with best effort. Color rules ✅: "the one in each corner being
red"; "no red ball and blue ball are adjacent" (impossible taken literally) is
read as a checkerboard, with a note. A thing named before its grid ("a gold
ball in the middle of a grid") is the grid's middle. Beside ✅: "to the right
of the grid", "off to the left", "in front of", "behind", "by 2 m", "by half
the distance between the balls"; with no thing named, beside what came
before.

---

## 5. Materials

One **layered physical model** covers what POV-Ray splits into pigment, finish,
normal and interior. Every key is optional; phrases and named materials fill in
the rest.

```yaml
material:
  base: oak                    # a named library material to start from
  color: honey                 # or [r, g, b], #hex, a pattern (below)
  roughness: 0.35              # 0 mirror … 1 chalk
  metallic: 0                  # 0 dielectric … 1 conductor
  clearcoat: { amount: 1, roughness: 0.05 }    # varnish, car paint
  sheen: 0.3                   # cloth, velvet, dust
  transmission: 0              # 1 = glass-like
  ior: 1.52                    # or a name: glass, water, ice, diamond, flint
  dispersion: 40               # Abbe number (lower = more rainbow)
  absorption: { color: green, distance: 10 cm }   # tinted thick glass, deep water
  subsurface: { color: peach, distance: 3 mm }    # skin, wax, marble, milk
  thin_film: { thickness: 450 nm }                # soap bubbles, oil slicks
  anisotropy: 0.6              # brushed metal direction
  emission: { temperature: 2700K, strength: 5 }   # or color, or spectrum (below)
  bump: { pattern: wrinkles, depth: 0.5 mm, scale: 2 cm }
  layers: [wet, dusty]         # surface states, see below
```

**Surface states** (layers applied over any material): `wet`, `damp`, `dusty`,
`dirty`, `rusty`, `scratched`, `worn`, `frosted`, `snow-covered`, `mossy`,
`peeling paint`. Each has an amount, for example `wet: 0.5`, plus where it
collects: tops, crevices, edges.

**Emission spectra**: `temperature: 2700K` (blackbody), `color:`, `laser: 532 nm`,
`neon` / `argon` / `sodium` / `mercury` (gas line spectra), `led: white` (blue
pump plus phosphor). Spectral from day one, so these are physical rather than RGB
approximations.

**Named material library**: the equivalent of POV-Ray's `metals.inc`,
`golds.inc`, `glass.inc`, `woods.inc`, `stones.inc` and `textures.inc`, defined
in code and addressable by phrase or `base:`:

- metals: gold, silver, copper, brass, bronze, chrome, steel, brushed steel,
  aluminum, iron, rusty iron, pewter
- glass and liquids: glass, flint, crystal, frosted glass, ice, water, milk,
  coffee, wine, honey
- woods: oak, pine, walnut, maple, cherry, teak, birch, mahogany,
  driftwood, plywood
- stone: marble, granite, slate, sandstone, concrete, brick, terracotta,
  cobblestone, asphalt
- plastics and paint: plastic, rubber, car paint, matte paint, gloss paint,
  enamel, lacquer
- fabric: cotton, wool, denim, silk, satin, velvet, felt, knit, leather, fur, feathers
- organic: skin, hair, leaf, bark, petal, grass, moss, chitin, alien skin
- other: paper, cardboard, porcelain, ceramic, wax, chalk, clay, snow, mud, sand

Status: ✅ color, roughness, glow, temperature, about two dozen material
words, optical materials by name (`ior: flint`, sapphire, diamond…), and
`dispersion` as an Abbe number; material maps (`metallic`, `transmission`,
`ior`, `emission` with `gas: neon`) are read, and `sheen`, `subsurface`,
`thin_film`, `anisotropy`, `bump`, `layers` and `absorption` are reported as
not yet built.
M4 adds the layered model, named library, patterns and bump. M7 adds
subsurface, sheen, hair.

### Patterns (procedural textures)

Any color, roughness or bump value can be a pattern:

```yaml
color:
  pattern: marble
  colors: [white, gray, "#334"]   # color map, evenly spaced or with positions
  scale: 20 cm
  turbulence: 0.6
```

From POV-Ray's list: `checker`, `stripes`, `gradient`, `radial`, `noise` (`bozo`),
`fbm`, `marble`, `wood` (rings plus grain), `granite`, `agate`, `cells`/`voronoi`
(`crackle`), `brick` (mortar width), `hexagon`, `tiles`/`pavement`, `spots`
(`spotted`), `leopard`, `onion`, `spiral`, `ripples`, `waves`, `wrinkles`, `dents`,
`bumps`. Modifiers: `scale`, `turbulence` (octaves, lambda, omega), `warp`,
`frequency`, `phase`, wave shapes. Mapping: planar, spherical, cylindrical,
box, triplanar, uv. Status: ✅ checker, M4 the rest.

---

## 6. Lights

```yaml
lights:
  - sun: { time: "17:40", date: 2026-12-21, latitude: 45 }  # or elevation/azimuth
  - name: desk lamp
    spot: { at: [0.4, 1.1, -0.3], toward: keyboard, angle: 40, softness: 0.3 }
    temperature: 3000K
    strength: 60 W
  - area: { on: ceiling, size: [60 cm, 60 cm] }
  - laser: { from: [-3, 1, 0], toward: ice cube, color: 532 nm, width: 2 mm, power: 5 mW }
```

Types: `point`, `spot` (angle, falloff), `area` (rectangle, disc, sphere; soft
shadows), `sun` (from time and place or angles), `moon` (with phase), `sky`
(physical or gradient), `laser` (collimated), and any object with `emission`.
Options: `strength` in watts or lumens, falloff, `casts_shadows: false`,
`visible: false` (POV `looks_like` and `shadowless`), `light_group`. Status:
emissive objects ✅, spotlights and flood lights ✅ (below), the rest M4.

Spotlights and flood lights work today as objects:

```yaml
  - name: wall light
    is: a warm flood light        # "spotlight" (35° beam) or "flood light" (100°)
    at: [-2.2, 3.0, 0.5]
    aim: [-1.6, 0.6, 0]           # a point, an object's name, or down/up/north/…/camera
    beam: 110                     # full cone angle in degrees; edges fade softly
    brightness: 2.5
    temperature: 3200 K
```

The lamp itself is a point; a small dark housing is drawn behind it.

---

### Standing water ✅

```yaml
ground:
  color: "#4a5872"
  flooded:                      # or just `flooded: 1 ft`
    depth: 1 ft
    is: rippled water           # calm/still/glassy, rippled, choppy/wavy; murky/muddy
```

The water is a real layer: it reflects (more strongly at low angles), lets
you see the ground beneath, absorbs red light with depth (measured values for
pure water), and its surface carries small waves that break up reflections.
Lamps light the ground under the water directly; the bending of their light at
the surface and the bright patterns it would focus are left out for now. A
`puddle` is the same water as a thin oval on the ground.

---

## 7. Atmosphere, sky and weather

```yaml
sky: { type: physical, time: sunset, haze: 0.3 }      # or clear, overcast, night, gradient
atmosphere:
  fog: { density: 0.05, thicker_near: water, falloff: 2 m, color: white }
  haze: 0.2
  dust: { in: room, amount: 0.3 }                       # makes light shafts visible
volumes:
  - name: steam
    shape: { cylinder: { radius: 1 m, height: 8 m } }
    at: geyser
    media: { scatter: white, density: { pattern: fbm, scale: 0.5 m } }
weather: { rain: heavy, wind: 10 km/h }                 # rain, snow, hail, drizzle
```

From POV-Ray: `fog` (uniform and ground fog with altitude falloff), `media`
(absorption, emission, scattering, density patterns), `sky_sphere`, `rainbow`,
`background`. In addition: physical sky (Rayleigh and Mie), clouds, weather
systems that also add surface states (rain → `wet` everywhere, snow →
accumulation on upward surfaces). Status: gradient sky ✅, M5 media and fog,
later weather.

---

## 8. Camera

✅ today: `position`, `look_at`, `lens`, `f_stop`, `focus`, `roll`. To add:

- `type`: `perspective`, `orthographic`, `fisheye`, `panoramic`/`equirectangular`, `tilt-shift`
- `bokeh: { blades: 6, rotation: 15 }` (aperture shape)
- `exposure` in stops, `iso`, `shutter` (for motion later)
- `framing`: `close-up`, `medium`, `wide`, `over the shoulder of: boy`, `rule of thirds`
- `height`: `eye level`, `low`, `overhead`, `bird's eye`

---

## 9. Definitions, reuse and the concept library

The equivalent of POV-Ray's `#declare`, `#macro` and `#include`, without needing
to program:

```yaml
include: [my_furniture.yml]          # other scene files' definitions

define:
  materials:
    old brass: { base: brass, roughness: 0.4, layers: [{ dirty: 0.3 }] }
  objects:
    stool:                           # a reusable concept, built from parts
      parts:
        seat: { cylinder: { radius: 18 cm, height: 3 cm }, at: [0, 70 cm, 0], is: oak }
        legs:
          around: { count: 3, radius: 14 cm }
          of: { cylinder: { radius: 1.5 cm, height: 70 cm } }
          is: old brass
      anchor: floor
      front: +z
      params: { height: 70 cm }      # usable in prose: "a tall stool"

objects:
  - name: left stool
    is: a stool
    at: [-1, 0]
  - three stools in a row next to the bar   # prose can use defined concepts too
```

- **Built-in concepts** (code, `tracer-concepts`): scene types, objects, body
  plans, phenomena. They live in the same namespace as file definitions, so
  `is: a mailbox` and `is: a stool` work the same way. A file definition that
  shadows a built-in produces a warning.
- `tracer concepts` lists everything known, with parameters, parts, states and
  the words that refer to each.
- A concept can be **parameterized** (`params`). Size and style words in phrases
  map to parameters: "a tall stool" scales `height`.
- Status: ✅ `define: { materials: …, objects: … }`, used by name in phrases
  ("old brass cylinder", "a stool") or with `use:`; fields given on the object
  override the definition's. M6 for parts, params and the built-in library.

---

## 10. Render settings

✅ `width`, `height`, `quality` (draft, preview, final), `samples`, `bounces`,
`seed`, `exposure`, `clamp` (caps indirect light per sample to remove
fireflies; 0 = off; trades a little energy for less noise), `denoise` (on by
default: an edge-preserving filter with fixed formulas, no neural network;
`denoise: false` or `--no-denoise` turns it off). The default image is
1600×900. `understanding`: `strict` (the default: only what is said, the rest
reported) or `best-effort` (guesses what vague words mean, such as a 5 by 5
grid when no count is given, and reports each guess); `--best-effort` on the
command line wins. `style` is read
(realistic, stylized, painterly, impressionist, pointillist, lithograph,
sketch, voxel) but only realistic is built. To add: `variation`,
`transport` (auto, path, bidirectional, photon), `caustics: true`, `region`
(render a crop).

---

## 11. When a word isn't understood

- **Typos** are corrected when the word is not English, exactly one known
  word is one edit away, and the word is at least four letters long
  ("polishd" → polished). Real English words are never corrected ("range"
  stays "range"); English comes from the bundled Open English WordNet. The
  report says so as a warning.
- **Words that qualify** what is said (hedges such as "about", degrees such
  as "slightly", "not", "except", "like") are reported as "noted, not used
  yet" until tracer gives them a meaning.
- **Things tracer has no word for** are named as such when the dictionary's
  most common sense of the noun is a physical thing ("'staircase': a thing
  tracer doesn't know yet").
- **Unknown words and keys** are reported with the closest known words
  ("'colr' (did you mean 'color'?)"). Nothing is guessed silently.
- **Unknown nouns** become pink placeholder boxes, named after the noun.
- `tracer wishlist examples/*.yml` gathers everything not understood across
  any number of scenes, counts how often each item came up, and writes a
  plain-language enhancement request ("Things to model", "Words not
  understood", "Understood but not built yet", skipped prose) ready to hand to
  a person or to Claude. `--out wishlist.md` saves it.
