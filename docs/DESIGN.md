# tracer — design

A renderer that takes scene descriptions written in natural language (inside a
small YAML file) and produces physically based images. The program's
understanding of what words mean lives in **code**: a growing, hand-built
taxonomy of concepts, generators and phenomena. No downloaded AI models, no
neural rendering, no downloaded assets. The product is the code.

## 1. Decisions so far

| # | Question | Decision |
|---|----------|----------|
| 1 | Visual target | **Realistic by default**, with a **stylized** option (`render.style`) |
| 2 | Language strictness | Controlled natural language that keeps growing; unknown words are reported and unknown nouns render as labeled placeholders |
| 3 | Spectral rendering | From the start (M0) |
| 4 | Who grows the vocabulary | Both, mostly Claude |
| 6 | Things not mentioned | Filled with plausible defaults from the scene type; everything invented is listed in the report |
| 7 | Repeatability | Same text → same image; `seed` / variations explore alternatives |
| 8 | Conflicting statements | Later statement wins, with a warning |
| 9 | Speed | Offline-quality finals (minutes OK) plus a fast preview mode |
| 10 | Motion | Still images only, for now |
| 11 | Spec | Example scenes in `examples/` are the spec and long-term test suite |

## 2. Pipeline

```
YAML (prose + optional structure)
  │  [1] normalize     units, numbers, plurals, synonyms, punctuation
  │  [2] parse         noun phrases, modifiers, relations, actions → claims
  ▼
Semantic scene graph   entities, attributes, relations, states, poses   ← the "understanding"
  │  [3] resolve       coreference, scene-type defaults, conflict rules
  │  [4] solve         spatial constraints → concrete transforms
  │  [5] generate      concepts → geometry, materials, lights, media
  ▼
Render scene           primitives, SDFs, meshes, materials, media, camera
  │  [6] render        spectral light transport
  ▼
Image + report         PNG and "what I understood" (unknown words, inventions, warnings)
```

Every arrow can be dumped for debugging. The **report** matters as much as the image:
it is how vocabulary grows.

The language front end never talks to the renderer directly. Prose is
compiled into exact keys first (crate `tracer-lang`; `tracer compile` prints
the result), so prose and keys reach the semantic graph (crate
`tracer-scene`) by one path.

**How the compiler reads** (decided; research in `docs/research/`,
especially `open-source-systems.md`):

1. **Word classes.** One lexicon gives every word its classes and senses (thing,
   part, region, dimension, color and color modifier, material, finish, relief,
   pattern, overall / side / proportion size words, degree, hedge, quantifier,
   ordinal, unit, relation, pronoun, negation, verb kinds). Each class keeps its
   own table beside the code that gives it behavior; the lexicon only indexes
   them. Open English WordNet tells real English from typos, physical-thing
   nouns from others, and the nearest written concept. The `is:` phrase reader
   uses the same lexicon.
2. **Phrases.** Flat chunks over word classes: noun phrases, measures,
   relation phrases, predicates; the verb is found first. Measures build
   bottom up as typed values. All matches are collected and settled by one
   rule (longest, earliest, table order); where classes cannot decide, the
   alternatives wait for later passes.
3. **Kinds of meaning.** About a dozen frames (exists, naming, relation,
   has-part, made-of, dimension, comparison, orientation, appearance,
   arrangement, light, camera, define, remark), each a statement, instruction
   or remark, with polarity and certainty. Each slot decides whether a mention
   may create a thing. The existing matcher is kept and its slots typed by
   word class; tables shrink family by family; no row names a scene noun.
4. **Discourse.** One reader for the whole file. Things keep every name and
   word said of them; groups know their members; a tour cursor follows "next",
   "again", "beyond it"; speaker definitions (units, "we call these rows") are
   kept. Reference runs in ordered passes from precise to loose (names, exact
   phrase, "X is a Y", head noun with every known modifier, kind or generic
   word, a part of something, pronouns and "the one"); a modifier clash blocks
   a link; things under negation or doubt cannot be referred to; salience only
   breaks ties. Every choice is reported.
5. **Emit.** No arithmetic: relative and hedged values are written as keys
   (`height: { times: 2, of: red block }`, `{ about: }`, `{ same_as: }`) and
   solved in `tracer-scene`, which adds constraints a sentence at a time,
   strongest rank winning (said, borrowed, concept default, scene default).
   Changes to parts are written inside `parts:` (`parts: { wheels: { is:
   chrome } }`). Things from prose are named from the description ("blue
   block"), parts by path (`stairs.blue block`), grid members as
   `sphere[3,3]`.

A comparison shapes the drawing: "squares alternating like a chessboard"
carries alternation over even before tracer knows what a chessboard is, and
"almost like an impossible tractor" carries the traits the speaker meant.
Until resemblance is built (step 8), a comparison adds no thing of its own
and the report says what it could not carry over.

Progress is measured by fact scores on the fuzziness corpora, with blind
descriptions of sibling scenes kept unopened until a step's end.

**Scale is the constraint to watch.** The corpora so far are tiny; real use
brings many more phrasings, synonyms and kinds of thing. Shape, size and
material words now sit as tables in one file (`phrase.rs`), which will not
hold many kinds of object or material: they move into the concept library
(step 7), organized by kind, before that file grows much further. Each rule
the reader gains must be a general one (a word class, a phrase position, a
construction such as "the top of X"), never a phrase fitted to one scene.

## 3. Scene file (provisional)

The full structured vocabulary (target and status) is in [LANGUAGE.md](LANGUAGE.md).

```yaml
scene: |
  Prose. Any length. Vague or exact.
details:          # optional, applied in order after `scene`; later wins
  - More prose about things already mentioned.
objects:          # optional structured entries, mixable with prose
  - name: left lamp
    is: a brass desk lamp
    at: [1.2, 0.75, -0.3]
camera:          # optional prose or structure: position, look_at, lens_mm, f_stop, focus
render:
  style: realistic      # realistic | stylized
  width: 1280
  height: 720
  quality: final        # preview | final
  seed: 1
  variation: 0          # change for an alternative reading of vague text
```

M1 reads the structured parts today; see `examples/18_structured_table.yml`.
- An object can be a phrase (`- a polished gold sphere`) or keys. `is:` takes a
  short phrase: shape word, size word, color with shade, material and finish
  words. Unknown words are reported; an unknown noun becomes a placeholder box.
- `at: [x, y, z]` is the center; `at: [x, z]` means resting on the ground there;
  no `at` lays objects out in a row (reported as invented).
- `camera:` takes `position`, `look_at` (point or object name), `lens`,
  `f_stop`, `focus` (distance or object name), `roll`.
- `ground:` and `sky:` take a phrase or keys; leaving them out invents defaults.
- `tracer explain file.yml` prints what was understood and the report.

Units: anything stated ("three feet", "2 m", "an inch") is converted. Internally
the unit is **meters, y-up, right-handed**. Wavelengths are nanometers, 380–720.

## 4. Knowledge model

The taxonomy has layers that can be combined freely:

1. **Scene types (archetypes)**: office, bedroom, street, farm, alien world, void,
   arena… They supply what is expected (walls, ceiling, light sources, ground,
   sky), scale, default lighting and camera framing. Anything filled in this way is
   marked *invented* in the report.
2. **Concepts and generators (nouns)**: parameterized builders with world knowledge:
   typical size, named parts, default materials, usual placement, possible
   states. `mailbox` has `door` (hinged), `flag`, `post`. `blinds` is an array of
   slats with `tilt`. `keyboard` is an array of keys.
3. **Appearance (adjectives and materials)**: color, material (oak, painted,
   brushed metal, ice, skin, fur, feathers, carpet), surface state (wet, dusty,
   polished, scratched), size and shape modifiers. Independent of the noun, so
   "wet carpet" and "glowing tentacle" work automatically.
4. **Phenomena**: light and media: sunlight, lamps, lasers, glow, fog with a
   density profile, smoke, steam, dust in light shafts, dispersion, caustics,
   iridescence, fluorescence.
5. **Relations (prepositions)**: spatial constraints such as `on`, `above(d)`,
   `inside`, `near`, `left_of`, `between`, `facing`, `in a grid`, `around`,
   `intersecting`. They are relative to entities or explicit coordinates.
6. **Bodies, poses and actions (verbs)**: see §5.

**The concept library.** The kinds of things tracer knows grow with every
request (dragons, campers, mailboxes), and nothing is tuned for one kind of
scene. A concept is a named description in the scene language's own
structured form, the same form as a `define: objects:` entry: its words
(synonyms), parts (each a shape, a generator or another concept: a camper's
`body`, `windows`, `wheels`), typical size, anchor and front, attach points
(`hitch`) and states (`door: open`). Built-in concepts are data files in
`crates/tracer-scene/concepts/`, read through the same path as `define:`, so
a scene's own definitions add to the library or override it, and adding a
concept takes one file and its tests. **Behavior is code**: what can't be
written as parts (a dragon's curving body, branching trees, draped cloth, a
hinge opening) is a generator in Rust that any concept's parts can use. A
person changes one thing by naming its part, and an object's fields merge
into the named part of its concept: "chrome wheels" sets `parts: { wheels:
{ is: chrome } }`, "a camper with more windows" raises the window count, "a
stripe down the side" adds a stripe to the body. The prose reader finds nouns,
parts and their synonyms through the library, so it never changes when a
concept is added. The lexicon (synonyms, color names, plurals, material
aliases) is data, because it is cheap to extend.

**Dictionary data.** Word classes, synonyms and kind-of and part-of links
come from Open English WordNet (CC BY 4.0, compatible with GPLv3; a
maintained descendant of Princeton WordNet, attribution to both), read by
tracer's own small reader. It makes any noun recognizable and routes a word
up its kind-of links to the nearest written concept ("pickup: drawn as a
truck"). It has no counts, places or fronts, so concepts write those; a
written concept always wins. Research: `docs/research/concepts.md`.

## 5. Figures, poses and interactions

People, robots, animals and imaginary creatures share one system:

- **Body plans**: a skeleton template plus a shape generator:
  `biped` (human, robot, alien humanoid), `quadruped` (llama, dog, horse),
  `bird` (chicken), `radial/tentacled` (alien), `custom` (composed from parts:
  "six legs, three eyes on stalks"). Proportions are parameters (age, build,
  species), and **species are presets** over a body plan.
- **Who a person is**: age (infant to elderly, changing proportions, posture
  and skin), gender and gender presentation (proportions, hair, clothing,
  never assumed when unstated; unstated means a reported default), height,
  weight and build (slim, stocky, muscular, heavy), and facial
  characteristics (face shape, nose, eyes, brows, lips, jaw, skin tone,
  freckles, wrinkles, beards, glasses). All are parameters on the body plan,
  so "a tall elderly woman with glasses" is one figure with four settings.
- **People are dressed**: clothing is a first-class part of every figure,
  not an add-on. Unspecified clothing is invented to suit the setting
  (a bedroom → pajamas, a street at night in the rain → a coat) and reported.
- **Crowds and groups**: many figures from one description ("a crowd of
  commuters", "a family of four", "a line of people waiting at a bus stop",
  "a choir in three rows"). Variation in age, build, clothing and pose comes
  from the seed. Group shapes (cluster, queue, ring, rows, scattered) and
  facing come from the spacing research in §5a-ii. Groups of animals work the
  same way (a flock of chickens).
- **Surfaces**: skin (subsurface scattering), fur and feathers (procedural shells
  or strands, later), metal and plastic panels for robots, clothing as layers over
  body regions.
- **Levels of detail** (one skeleton, several bodies, chosen by `style` or per figure):
  - *abstract*: stick figure, wooden artist's mannequin, capsules and spheres,
    blocky or low-poly figures, silhouettes, wireframe or glowing-line people
  - *stylized*: clay or toy proportions, cartoon heads, simplified hands
  - *detailed*: anatomical proportions, faces with expression, hands with
    fingers, hair, clothing with folds
- **Poses**: standing, pointing (at a target, by IK), waving, sitting (on a chair,
  a bench, the ground, cross-legged), walking and running (a stride phase, so
  the same word gives a believable mid-step pose), lying down (on the back,
  side or front; in bed, on grass), kneeling, crouching, lunging, reaching,
  leaning, holding, carrying, driving, riding, sleeping, plus joint overrides.
  Solved with inverse kinematics against targets, with balance and ground
  contact checked so feet don't float or sink.
- **Subtle body language**: the difference between a pose and an expression
  is in small things: weight shifted to one leg, a slight head tilt, shoulders
  raised or dropped, hands relaxed, clasped or fidgeting, arms crossed or open,
  leaning toward or away from someone, gaze direction. These are parameters
  layered on any pose, so "standing, a little nervous" is standing plus
  raised shoulders, clasped hands and averted gaze.
- **Emotion and state** (later): happy, sad, laughing, crying, sleepy, asleep,
  angry, tired, alert, fearful, surprised, bored, in love. Each maps to facial
  parameters (brows, eyelids, mouth, gaze; tears, flushed cheeks) and to body
  language (posture, slump, tension, head tilt, hand position), so "a tired
  man" changes the whole figure, not just the face. Abstract figures show
  emotion through posture alone. Intensity words such as "slightly",
  "very" and "on the verge of" scale it.
- **Affordances**: objects say how bodies use them, so poses snap into place
  without coordinates. A chair has a seat surface, a backrest and a front
  direction. A bed has a lying surface, pillow end and covers. A car has
  seats, a steering wheel, pedals and door openings. A bench, a stool, a
  couch, stairs (step heights) and a doorway work the same way. "Sitting in the
  driver's seat with one hand on the wheel" resolves through the car's
  affordances. Covers (blankets) drape over a lying figure using the same
  draping as §5a textiles.
- **Actions** map to poses and states, not animation: "opening a mailbox" → door
  open about 100°, hand IK target on the handle.
- **Interactions** are multi-figure constraint sets:
  - *shaking hands*: facing each other at arm's length, right hands meeting at a shared point.
  - *sword fight*: lunge and parry poses, swords held in hands, blades crossing at a contact point.
  - *feeding the chickens*: a crouching figure, a hand extended, chickens oriented toward the hand.
- **Held objects** attach to a hand socket.

**Risk:** realistic humans with no downloaded assets are the hardest goal here.
The path is procedural anatomy (SDF/mesh with proper proportions), good skin
shading and IK. Early results will look like well-lit mannequins and should
improve with each milestone. `style: stylized` embraces this with clay or toy
proportions.

## 5a. Vocabulary catalog (target domains)

These are not a fixed list, just the areas the taxonomy has to grow into.
**Each area gets its own research pass when its milestone arrives**
(how real things look, are built, are sized and are arranged, and how other
renderers and procedural systems handle them) before any code is written for it. Each
entry notes the technique that probably backs it.

**Surface qualities** (apply to anything)
- roughness, shininess, gloss, matte, satin, polished, brushed, scratched,
  worn, dusty, dirty, rusty, weathered, painted (and peeling), varnished.
- **wetness** darkens porous albedo, adds a thin clear coat, forms puddles on
  flat ground, and adds drops and streaks on vertical surfaces.
- frost, ice glaze, snow cover (accumulates on upward-facing surfaces).
- Backed by layered materials (base + clear coat + dirt/wetness masks),
  GGX microfacets and procedural noise masks.

**Materials as a continuum** (surfaces → volumes)
- metal, glass, wood, fabric, tile, stone, plastic, ice … through
  translucent and dense-scattering stuff (jello, wax, milk, marble, skin,
  frosted ice) to pure volumes (smoke, fog, vapor, steam, clouds, dust).
- One model spans it: a surface (reflection, refraction) that may enclose a
  medium (absorption, scattering, emission, density). Jello is a refractive
  boundary over a colored, lightly scattering medium; smoke is a medium with
  no boundary; frosted glass is a rough boundary over a clear medium. "All
  the things in between" are parameter settings, so the vocabulary maps words to
  points along these axes: clear ↔ cloudy ↔ opaque, smooth ↔ rough, empty ↔ dense.

**Liquids**
- water, juice (orange, apple, grape), coffee, tea, milk, soda (cola, clear
  soda with bubbles), wine, beer (foam), honey, oil.
- Each is an absorption and scattering spectrum (coffee absorbs strongly,
  milk scatters, juice is pulpy and cloudy) inside a refractive boundary.
- Liquids in containers: fill level ("half full"), a meniscus, a surface
  that is level whatever the container's tilt, bubbles (soda, beer), condensation
  droplets on cold glasses, foam, spills and puddles.

**Still life (Renaissance and Dutch Golden Age)**
- vessels: vases, bowls, pitchers, goblets, roemers (green glass wine glasses), silver and
  pewter plates, ceramic jugs, baskets
- fruit: apples, pears, grapes (bunches, bloom on the skin), lemons (a peeled
  spiral), oranges, pomegranates (split), plums, cherries, figs, peaches (fuzz)
- flowers: tulips, roses, peonies, lilies, irises, in vases and fallen
  petals; insects (a fly, a butterfly)
- other: bread, cheese, oysters, nuts, a skull, a candle (lit or snuffed),
  books, an hourglass, a pocket watch, a musical instrument, a knife over
  the table edge, a draped tablecloth or rug on the table
- lighting: a single window light from the upper left, a dark background
  (chiaroscuro), and a stone or wooden ledge. A scene type `still life` supplies these.

**Geometric and abstract shapes**
- primitives: sphere, cube and box, cylinder, cone, pyramid (square, triangular,
  n-sided), prism (n-sided), torus, capsule, disc, ring, rounded box
- Platonic solids: tetrahedron, cube, octahedron, dodecahedron, icosahedron;
  later Archimedean solids, stars (stellations), and higher-dimensional
  objects projected into 3D (hypercube or tesseract, 16-cell, 24-cell), with a 4D
  rotation angle
- **construction**: solid, hollow (a shell of given thickness), wireframe or
  edges only (each edge a rod or tube), faces only, and combinations
- **per-part materials**: each edge, face or segment can have its own material,
  such as a cube whose twelve edges are different neon colors, a glass cube with
  glowing edges, or alternating faces of gold and black
- arrangements: grids, spirals, nested shapes (a cube inside a sphere inside a
  dodecahedron), CSG combinations

**Terrain and landforms**
- mountains (alpine peaks, ridges, rounded old mountains, volcanoes with
  craters, mesas and buttes, spires), hills (rolling, terraced), valleys,
  canyons, cliffs, dunes, plains, plateaus, craters, riverbeds, shorelines.
- undulating surfaces in general: gentle rolling ground, sine-wave and ripple
  fields, sand ripples, abstract wavy sheets.
- Backed by heightfields and SDF terrain from procedural noise: fbm for hills,
  ridged multifractal for mountains, domain warping for natural shapes, and
  terracing, with simple erosion-like filters later. Materials are assigned by
  slope and altitude (snow above a line, rock on steep faces, grass on flats,
  scree at the foot of cliffs). Words like "jagged", "gentle", "snow-capped",
  "distant" and "towering" map to parameters.

**Optics and translucency**
- opacity scale: transparent, clear, translucent (light through, image
  blurred), semi-opaque, opaque; translucent fabrics (sheer curtains, lampshades,
  paper, leaves) via thin-wall diffuse transmission.
- optical materials with real indices of refraction and dispersion (Abbe
  number): crown glass (BK7), flint glass, fused silica, quartz, sapphire,
  diamond, cubic zirconia, acrylic, polycarbonate, water, ice, oil; later
  birefringence (calcite double image) and polarization.
- lenses: biconvex, plano-convex, biconcave, meniscus, cylindrical, Fresnel,
  built as intersections and differences of spheres and cylinders (works with
  M1.5 shape combining). Magnifying glasses (lens + rim + handle), spectacles,
  prisms, beam splitters, mirrors (flat, concave, convex), crystal balls,
  water drops as lenses.

**Textiles and soft goods**
- blankets, sheets, towels, curtains, rugs, carpet, tablecloths, pillows.
- *covering* or *draped over* is a relation: the cloth shape is generated by
  **procedural draping** over the support geometry (drop, settle, fold
  noise), not by full cloth simulation, at least at first.
- weaves: cotton, linen, wool, knit, denim, silk/satin (anisotropic sheen),
  velvet (retroreflective sheen), fleece, canvas, burlap, lace (cut-outs),
  tweed, corduroy (ribbed). Sheen BRDF, with fiber normal maps done
  procedurally; thin fabric is translucent when backlit (curtains).
- by use:
  - sheets and blankets: tucked, rumpled, folded, draped over a bed or chair
  - clothing: shirts, pants, dresses, as layers on bodies with pose-driven folds
  - curtains: hanging folds, tied back, sheer or blackout, moving in a breeze
  - upholstery: fabric or leather stretched over furniture, with buttons,
    seams, wear on the arms
  - rugs: flat-woven or pile, patterned (Persian-style patterns are procedural), fringed
  - carpet: pile height, loops versus cut pile, wall-to-wall
- patterns on fabric: stripes, plaid and tartan, gingham, polka dots,
  floral (procedural), herringbone.

**Clothing**
- types: shirts (button-down, tee shirts, polos, blouses), sweatshirts and
  hoodies, sweaters, pants (jeans, slacks, shorts), skirts, dresses, jackets,
  coats, robes, pajamas, socks, shoes (sneakers, boots, sandals, heels),
  hats (cap, beanie, fedora, sun hat), helmets (bike, construction, knight's), gloves, scarves, ties,
  armor, robot panels.
- styles: solid colors, stripes, plaid, checks, polka dots, florals and other
  procedural patterns, printed logos (procedural only), and textures and fabrics (§ textiles)
  such as denim, knit, fleece, leather, silk, corduroy.
- fit and state: tight, loose, baggy, rolled-up sleeves, untucked, unzipped,
  wet, wrinkled, muddy.
- Layers over body regions of a body plan, with pose-driven folds.

**Hair, fur and feathers**
- hair (length, curl, color), fur,
  feathers (chickens), alien filaments.
- Curve primitives with a hair BSDF (later), shells for short fur, card
  geometry for feathers.

**Plants**
- trees by species (oak, pine, birch, palm, maple, willow, dead tree),
  shrubs, hedges, grass, flowers (rose, tulip, sunflower, daisy…), vines, moss.
- Procedural growth (L-systems or space colonization), instanced leaves and
  petals, leaf translucency, seasonal color (autumn maple, bare winter trees).

**Sky, celestial and weather**
- sun, moon (with phase), stars, time of day (dawn, noon, golden hour,
  sunset, dusk, night).
- Physical sky (Rayleigh and Mie scattering) so sunsets come out of the
  physics rather than a color table.
- clouds (cumulus, overcast, wispy): volumetric noise fields.
- rain (streaks, drops, splashes, wet everything), snow (falling flakes plus
  accumulation), fog, mist, haze, storms, lightning.

**Light sources and glow**
- lasers (narrow-band spectrum, collimated beam, visible only through haze),
  glowing energy blades in the light-saber style (an emissive core plus colored
  halo, best done as a volumetric glow around a bright core), glowing
  orbs, LEDs (tiny, saturated, narrow band; strips and matrices), neon
  tubes (gas line spectra bent along curves; text and shapes), traffic
  lights (colored lenses, one lit), street lamps (sodium orange, LED white),
  candles and fire (blackbody plus flicker shape), screens (emissive textures),
  bioluminescence (alien speckles).
- **atmospheric illumination**: skylight, sun and moon light, light shafts
  ("god rays") through haze, glow halos around lamps in fog, light pollution
  on low clouds at night, rim light at sunset.
- Backed by emitter spectra (blackbody, Gaussian, gas line lists),
  emissive volumes, next-event estimation with many-light sampling (a
  city street can have hundreds of small lights), and participating media.
- Camera-side glow (bloom, flare, starbursts on small bright lights) is a
  post-process tied to aperture shape, applied on purpose, never by default.

**Built environment**
- roads (asphalt, lane markings, curbs, sidewalks, crosswalks, puddles),
  houses (procedural: footprint, roof type, windows, doors, siding),
  buildings and skyscrapers (procedural facades, glass curtain walls),
  street lights (emissive heads with directional profiles), traffic lights,
  signs, fences, mailboxes, benches.
- cars, trucks and bikes: procedural vehicle generator (body shape class,
  car paint with metallic flakes, glass, chrome, tires, headlights and
  taillights as lights).
- **Text on signs** needs a font. Decided (questions 32–34): tracer reads real
  free fonts (GPLv3-compatible or OFL licenses, recorded in CREDITS.md). A
  small set is bundled in the repo so scenes render the same everywhere;
  installed fonts and font files a scene names also work. Neon tubes use
  single-line (plotter/engraving) fonts such as Hershey or Relief SingleLine,
  whose strokes are already centerlines; printed and extruded 3D text use
  ordinary outline fonts. The built-in stroke font stays as a fallback.
- **Cursive neon** (script lettering) comes with font reading: a single-line
  script font gives it directly.

- driveways (concrete, gravel, pavers; oil stains, cracks with weeds),
  garages, fences (picket, chain link, split rail, wrought iron, privacy
  boards; gates; following terrain), walls, hedges, sheds, decks, patios.
- vehicles in more detail: sedans, SUVs, pickups, vans, sports cars, taxis,
  buses; doors, windows (open or closed), interiors with seats, dashboard and
  steering wheel (needed for people in cars), states such as parked, moving
  (motion is still a pose: wheels turned, slight blur later), lights on,
  dirty, wet.
- vehicles by era and style ("a 1960s fastback coupe with chrome wheels",
  "a 1980s pickup truck"), towing ("a pickup towing a camper"), campers and
  trailers, and parts a person can change by name: "a larger camper", "a
  camper with more windows", "a stripe down the side". A make or model name
  can't be in tracer's code or data (hard limit), so one written in a scene
  is reported, with the nearest generic kind suggested.

**Outdoor spaces** (scene types)
- yard, garden, park, street, driveway, parking lot, plaza, beach, forest,
  field, farm, mountainside, desert, alien plain, rooftop. Each supplies
  ground, typical objects, sky and lighting defaults, and scale.

**Interiors**
- rooms as a scene type: walls, floor, ceiling, baseboards, windows, blinds,
  doors, stairs, with room presets (office, bedroom, living room, kitchen,
  bathroom, garage, classroom, warehouse) that supply typical furniture.
- describing a room's aspects: dimensions ("a small 3 by 4 meter room",
  "high ceilings"), wall finishes (painted, wallpaper, wood paneling, brick,
  tile), floor (carpet, hardwood, tile, concrete), ceiling (flat, beamed,
  sloped, drop ceiling), trim and moldings, which wall the windows and doors are on,
  light fixtures, clutter level ("tidy", "messy"), age and wear ("worn",
  "freshly painted"), and the light at a time of day.
- buildings from outside and in: storeys, roof shape, facade materials,
  windows lit or dark, doors, porches, storefronts with signs; a building
  can be entered, so its rooms connect to its exterior.
- furniture: chairs (office, dining, armchair, folding, stool), beds (single,
  double, bunk; frame, mattress, sheets, duvet, pillows), couches, desks,
  tables, shelves, dressers, nightstands.
- electronics: televisions (screen as an emissive texture, on or off, with
  reflections when off), monitors, keyboards, mice, lamps, phones, speakers.
- small things: books, mugs, plants in pots, rugs, pictures on walls, curtains.

**Creatures and characters**: see §5. Body plans plus species presets:
humans, robots, chickens, llamas, imaginary creatures, dragons (European:
four legs and bat-like wings; Chinese: long serpentine body, no wings, whiskers
and antlers), and whatever else is asked for later.

**Related ideas worth adding**
- water bodies (ocean waves, ripples, rivers, ponds), terrain (hills,
  mountains, craters, rocks, sand, mud), fire and candles, smoke, sparks,
  neon signs, glass bottles and liquids in containers, mirrors, reflections
  in windows at night, shadows as something you can describe ("long shadows").
- Camera language: "close-up", "from above", "wide shot", "shallow depth of
  field", "looking up at", lens and focus.
- Mood and lighting language: "moody", "warm", "harsh noon light", "overcast
  and soft". These map to lighting presets.

## 5a-ii. Future research topics

Not now; come back to these when the relevant milestones arrive.

- **Typical spacing and arrangement**: how real things sit relative to each other.
  Still-life objects overlap and stagger, never in a neat row. Cars park about
  0.5–1 m from the curb with set gaps. Furniture keeps walkways about 90 cm wide.
  Mugs sit within reach of a keyboard. People keep personal distances (about
  0.5 m intimate, 1.2 m social, more among strangers) and orient toward
  what they're doing or who they're with. Families and friends cluster, while
  strangers spread out. These become placement priors for scene types and relations (M2, M6, M7).
- **Body language and emotion** cues for posture and gesture (M7).
- **Procedural anatomy** for detailed figures without downloaded assets (M7).

## 5a-iii. Stretch goals: famous paintings as scenes

Raytraced interpretations of well-known paintings, written mostly in prose
in our own words and rendered by the system with no reference images. They test the
whole stack at once: composition, lighting mood, architecture, figures and
style. Each is an example file that grows as the vocabulary grows.

- **Edward Hopper, *Nighthawks* (1942)**: a corner diner at night seen
  through a large curved window, fluorescent light spilling onto an empty
  street, figures at the counter, a dark storefront across the street. Tests
  interiors seen through glass, artificial light at night, figures sitting
  and leaning, and a quiet mood. (`examples/21_night_diner.yml`)
- **Vincent van Gogh, *The Starry Night* (1889)**: a swirling night sky over
  a village with a church spire, a flame-like cypress in the foreground,
  rolling hills, a crescent moon and haloed stars. Tests stylized rendering:
  brushstroke-like surface patterns, flow fields for the swirls, glowing
  halos, and `style: painterly`. (`examples/22_swirling_night.yml`)
- **M. C. Escher, *Waterfall* (1961)**: an impossible aqueduct whose water
  flows down and away and yet arrives back at the top of the waterfall that
  drives a wheel, on towers topped with compound polyhedra. Tests impossible
  geometry (Penrose-triangle construction that only closes from one camera
  position), polyhedra, stone and water. (`examples/23_impossible_waterfall.yml`)

**Later: oil-painting styles.** After *Nighthawks*, the painted styles become
their own track: painted versions of 3D scenes that keep physically good
lighting. Light transport stays physical, and the painting happens as a
stylization stage driven by the scene's own data (surface normals, depth,
object IDs, light direction): brushstrokes oriented along surface flow, color
quantized into a painter's palette, edges softened or kept. Van Gogh (thick
impasto, swirling directional strokes) and Monet (broken color, small
dabs, light and atmosphere over edges) are the first two to research,
then Seurat (pointillism: the image built from dots of pure color that mix in
the eye, a natural fit for a spectral renderer). Others can follow. Research first, per the §5a rule. No neural style
transfer: strokes and palettes are code.

**Strokes snapped to surfaces.** Neon outlines are fitted around an
object's invisible bounding rectangle rather than drawn point by point. The
same idea, curves laid onto a surface and following its shape, could
eventually drive painted brushstrokes: strokes snapped to the surfaces they
describe, oriented along their curvature or lighting.

**Voxel style.** A non-painterly rendering style: the scene rebuilt from
cubes on a grid at a chosen resolution ("voxel style, 5 cm blocks"), each
block taking its color and material from the surface or volume it replaces,
still lit and reflected physically. It can be a style for the whole image or a
per-object look ("a voxel tree"). Ray traversal over a sparse grid (DDA) keeps
it fast. Research first, like the painted styles.

## 5b. Camera

The camera is a physical thin-lens model on a 36×24 mm ("full frame") sensor,
so photographic language maps directly onto it:

| Said | Maps to |
|---|---|
| "a 50mm lens", "wide angle", "telephoto", "fisheye" (later) | focal length (wide ≈ 24 mm, normal ≈ 50 mm, tele ≈ 135 mm) |
| "at f/1.8", "shallow depth of field", "everything in focus" | f-number (shallow ≈ f/1.8, deep ≈ f/11 or a pinhole) |
| "focused on the mug", "focus at 2 meters" | focus distance (to an entity or a value) |
| "from above", "eye level", "low angle looking up", "over his shoulder" | position presets relative to subjects |
| "looking at the boy", "aimed at the mailbox flag" | look-at target (entity, part, or point) |
| "camera at (0, 1.6, 4)", "two meters behind the bench" | explicit or relative position |
| "close-up", "medium shot", "wide shot" | distance chosen so the subject fills the frame accordingly |
| "tilted", "dutch angle", "level" | roll |
| "landscape", "portrait", "square", "16:9" | aspect ratio |
| "exposed for the window", "dark and moody", "bright" | exposure |

When the camera isn't described, the scene type and the main subject choose it:
eye level, roughly 35–50 mm, focused on the subject, framed by the rule of thirds.

## 6. Vagueness, defaults and conflicts

- Described things are made **specific**. Undescribed things come from scene-type
  priors and concept defaults, and are listed as *invented*.
- A conflicting later statement **wins** and produces a warning.
- Pronouns and definite references ("he", "the card", "its eyes") resolve to the
  most recent compatible entity.
- Randomness is **seeded**: the same file always gives the same image. `variation`
  changes the seed used for interpretation choices.

## 7. Growing the vocabulary

1. Write or edit a scene in `examples/`.
2. Run it. The report lists **unknown words**, **ignored phrases**,
   **placeholders** and **invented items**.
3. Add lexicon entries or concept code for the gaps, plus a golden test
   (sentence → semantic graph snapshot).
4. Re-render. Old golden tests keep earlier vocabulary from regressing.

**Self-study from descriptions.** Descriptions of public-domain artworks
written for blind visitors (public domain, CC0 or CC BY only, each with its
source in `CREDITS.md`), from several sources with different writing styles
so tracer does not learn one house style. Openly licensed captioned image
sets (computer vision, driving scenes) may show which words, objects and
arrangements to write next. Tracer reads a description and renders it;
Claude compares the render with the description and, for comparison only,
the artwork's image (never committed, never used in rendering), then turns
what was missed into concept data, code and tests. Nothing is trained: what
improves is tracer's Rust code and vocabulary. Progress is the fact score
over the collection. Starts once spaces and people exist.

## 8. Rendering ladder

Physically based light transport, upgraded as scenes demand it:

| Capability | Needed by | Milestone |
|---|---|---|
| Spectral path tracing, BVH, diffuse/metal/glass/plastic, dispersion, blackbody | everything | M0 ✅ |
| Next-event estimation with MIS (spheres, boxes, discs, triangles, neon tubes, sky), GGX microfacets, hero-wavelength sampling, low-discrepancy pixel samples, split clear-coat reflections | everything | M1.6 ✅ |
| Spotlights and flood lights; light choice weighted by distance; edge-preserving denoiser (fixed formulas); smooth edges on bright lights; bump relief (water ripples, brick); absorbing liquids; lamplight under water | the neon scene | M1.8 ✅ |
| Displacement (relief that casts its own shadows), caustics under water | close-ups of brick, pools | M4 |
| Physical sun and sky model, sun as a sampled light | outdoors | M4 |
| Transforms, instancing, triangle meshes | composite objects | M4–M6 |
| Signed distance fields (ray marching) | creatures, organic forms, terrain | M6 |
| Participating media (heterogeneous fog, smoke, steam), visible beams | ice cube, alien world, light shafts | M5 |
| Subsurface scattering | skin, wax, ice | M7 |
| Bidirectional path tracing or Metropolis light transport | light through blinds, small openings | M8 |
| Photon mapping or vertex connection and merging | caustics through prisms, water, ice | M8 |
| Thin film, polarization, fluorescence | abstract light scenes | later |
| Fast preview (low samples, denoise by simple filtering, no neural) | iteration | M2+ |

## 9. Milestones

| # | Milestone | Proves |
|---|---|---|
| M0 | Core spectral path tracer, PNG output, demo scenes | renderer works ✅ |
| M1 | Structured YAML → render scene (`tracer-scene`), report, `tracer explain` | middle representation ✅ |
| M1.5 | Structured vocabulary: yaw/pitch/roll and transforms, more primitives, CSG, material keys, `define:` for materials and grouped objects; closest-match words; `tracer wishlist` | people can skip the language entirely ✅ |
| M1.6 | Image quality: next-event estimation with multiple importance sampling, emissive-shape and sky sampling, GGX microfacets, hero-wavelength spectral sampling, low-discrepancy pixel samples, optional firefly clamp; the fast low-resolution draft mode stays for tests | renders are clean, not grainy ✅ |
| M1.7 | Neon OPEN sign goal: stroke font as tubes, bent tube paths, brick texture, wall and puddle words, normalized gas spectra (`examples/27_neon_open_sign_structured.yml`) | glowing text lights a scene and reflects in water ✅ |
| M1.8 | Flood lights and spotlights; light choice weighted by distance; outlines fitted around objects; flooded ground with rippled, absorbing water; rough brick with recessed mortar; denoiser; smooth neon edges | the neon scene reads: wall, water, reflection ✅ |
| M2 | Coordinates, grids, units, relative placement in prose | parser, constraints (01 grid spheres from prose ✅) |
| M3 | Lexicon, report, placeholders, golden tests | the growth loop |
| M4 | Materials, environment, sky and sun, interiors basics | adjectives change appearance |
| M5 | Media, lasers, fog profiles | **ice cube scene** |
| M6 | Composite objects with parts and states, SDFs | mailbox, office, alien terrain |
| M7 | Body plans, poses, IK, held objects, interactions | **boy and mailbox, handshake, sword fight, animals** |
| M8 | Advanced transport (BDPT/MLT, photon mapping) | **blinds light, prisms, caustics** |

## 10. Crates

- `tracer-render`: spectral light transport, geometry, materials, image output (M0).
- `tracer-scene`: exact keys (the file format, `scene_file.rs` to build it in
  code), the semantic scene graph and the render-scene builder (M1).
- `tracer-lang`: the prose compiler: words, phrasings, references, into exact
  keys (M2–M3).
- `tracer-concepts`: scene types, generators, body plans, phenomena (M4+).
- `tracer-cli`: the `tracer` command.
