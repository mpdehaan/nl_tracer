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

The language front end never talks to the renderer directly. Both depend on the
semantic graph (crate `tracer-scene`, M1).

## 3. Scene file (provisional)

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

Inside the code a concept is a Rust type or registry entry. The lexicon (synonyms,
color names, plurals, material aliases) is data, because it is cheap to extend.
**Behavior** (how to build a llama, what "open" does to a hinge) is code.

## 5. Figures, poses and interactions

People, robots, animals and imaginary creatures share one system:

- **Body plans**: a skeleton template plus a shape generator:
  `biped` (human, robot, alien humanoid), `quadruped` (llama, dog, horse),
  `bird` (chicken), `radial/tentacled` (alien), `custom` (composed from parts:
  "six legs, three eyes on stalks"). Proportions are parameters (age, build,
  species), and **species are presets** over a body plan.
- **Surfaces**: skin (subsurface scattering), fur and feathers (procedural shells
  or strands, later), metal and plastic panels for robots, clothing as layers over
  body regions.
- **Poses**: named poses (standing, sitting, kneeling, lunging, reaching,
  pecking) plus joint overrides, solved with inverse kinematics against targets.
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

These are not a fixed list, just the areas the taxonomy has to grow into. Each
entry notes the technique that probably backs it.

**Surface qualities** (apply to anything)
- roughness, shininess, gloss, matte, satin, polished, brushed, scratched,
  worn, dusty, dirty, rusty, weathered, painted (and peeling), varnished.
- **wetness** darkens porous albedo, adds a thin clear coat, forms puddles on
  flat ground, and adds drops and streaks on vertical surfaces.
- frost, ice glaze, snow cover (accumulates on upward-facing surfaces).
- Backed by layered materials (base + clear coat + dirt/wetness masks),
  GGX microfacets and procedural noise masks.

**Textiles and soft goods**
- blankets, sheets, towels, curtains, rugs, carpet, tablecloths, pillows.
- *covering* or *draped over* is a relation: the cloth shape is generated by
  **procedural draping** over the support geometry (drop, settle, fold
  noise), not by full cloth simulation, at least at first.
- weaves: cotton, wool, knit, denim, silk/satin (anisotropic sheen),
  velvet (retroreflective sheen), fleece. Sheen BRDF, with fiber normal maps
  done procedurally.

**Clothing**
- shirts, jeans, jackets, dresses, hats, scarves, shoes, armor, robot panels.
- Layers over body regions of a body plan, with fit (tight, loose, baggy),
  sleeve and leg length, and pose-driven folds.

**Hair, fur and feathers**
- hair styles (short, long, curly, ponytail…), color, fur (llama wool),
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
- **Text on signs** needs a font. To keep "no downloaded assets", the plan is
  a small stroke or outline font defined in code.

**Interiors**
- rooms (walls, floor, ceiling, baseboards), windows, blinds, doors,
  stairs, furniture (desk, chair, bed, shelf, couch), electronics (monitor,
  keyboard, mouse, lamp), books, mugs, plants in pots.

**Creatures and characters**: see §5. Body plans plus species presets:
humans, robots, chickens, llamas, imaginary creatures.

**Related ideas worth adding**
- water bodies (ocean waves, ripples, rivers, ponds), terrain (hills,
  mountains, craters, rocks, sand, mud), fire and candles, smoke, sparks,
  neon signs, glass bottles and liquids in containers, mirrors, reflections
  in windows at night, shadows as something you can describe ("long shadows").
- Camera language: "close-up", "from above", "wide shot", "shallow depth of
  field", "looking up at", lens and focus.
- Mood and lighting language: "moody", "warm", "harsh noon light", "overcast
  and soft". These map to lighting presets.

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

## 8. Rendering ladder

Physically based light transport, upgraded as scenes demand it:

| Capability | Needed by | Milestone |
|---|---|---|
| Spectral path tracing, BVH, diffuse/metal/glass/plastic, dispersion, blackbody | everything | M0 ✅ |
| Next-event estimation, area lights, sun and sky model, GGX microfacets | interiors, outdoors | M4 |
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
| M2 | Coordinates, grids, units, relative placement in prose | parser, constraints |
| M3 | Lexicon, report, placeholders, golden tests | the growth loop |
| M4 | Materials, environment, sky and sun, interiors basics | adjectives change appearance |
| M5 | Media, lasers, fog profiles | **ice cube scene** |
| M6 | Composite objects with parts and states, SDFs | mailbox, office, alien terrain |
| M7 | Body plans, poses, IK, held objects, interactions | **boy and mailbox, handshake, sword fight, animals** |
| M8 | Advanced transport (BDPT/MLT, photon mapping) | **blinds light, prisms, caustics** |

## 10. Crates

- `tracer-render`: spectral light transport, geometry, materials, image output (M0).
- `tracer-scene`: semantic scene graph and render-scene builder (M1).
- `tracer-lang`: normalizer, lexicon, parser, coreference, report (M2–M3).
- `tracer-concepts`: scene types, generators, body plans, phenomena (M4+).
- `tracer-cli`: the `tracer` command.
