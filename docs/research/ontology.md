# An inheritable taxonomy of things to draw

Research for the concept library (`concepts.md`). Sources are listed in
`CREDITS.md` §4.

## Findings

**Existing ontologies supply words and kinds, never drawing knowledge.**
- Open English WordNet (CC BY 4.0, already approved): word → sense → kind-of
  chain, part-of (part, member, substance) and made-of links. Its hierarchy
  has several parents and mixes function (weapon, toy) with shape. No counts,
  places, sizes or fronts.
- ConceptNet (CC BY-SA, ideas only): flat word triples (IsA, PartOf, HasA,
  UsedFor, AtLocation, MadeOf); a checklist of fields for an entry.
- Cyc: contexts that each must be consistent, like a scene's `define:`
  overriding the library. SUMO, DOLCE, BFO: logic and top-level splits (thing,
  quality, event), already mirrored in tracer's separate tables.
- schema.org (ideas only): a variant "inherits all features from the base
  model, unless defined locally", varying on named dimensions. That is the
  variant rule to adopt.
- Wikidata (CC0): `subclass of` and `part of`, transitive; full of product
  names, so no bulk import.
- ShapeNet, PartNet, Visual Genome (papers only; data study-only or
  non-commercial): per-category upright and front, size in meters, symmetry,
  parts. PartNet's hand-written And/Or part templates (And splits a part into
  subparts, Or chooses a subtype; median depth 3) are the strongest precedent.
- Every system that needed counts, places, proportions, fronts and generators
  wrote them by hand per category.

**Kinds with variations.** Frames (Minsky): slots with defaults inherited
along kind-of, local values override. Defaults with exceptions: a penguin
blocks "birds fly"; practical systems use the most specific declaration plus a
declared order. Several parents: a fixed order, the first parent leading, the
rest filling gaps, conflicts reported. The basic level (chair, car, dog) is
where members share shape and parts; above it (furniture, vehicle) there is no
shape, below it (kitchen chair, coupe) a few changed features. A working data
model of inheritance (a game's entry files) uses four operations: set, add to
a number, scale a number, extend or remove from a list; its docs warn against
deep chains. Those four cover "a larger camper" (scale), "more windows" (add),
"chrome wheels" (set a part's material), "a stripe down the side" (extend),
"without a back" (remove).

**Generating families of objects.** Shape grammars (CGA) split and repeat
labeled boxes (lot, floors, windows), and derivation depth is level of detail.
L-systems give plant species as parameter sets over one generator, repeatable
with a seed. ShapeAssembly writes a shape as a short program of box parts
joined by `attach(part, other, point, point)`, `squeeze`, `reflect` and
`translate(count)`; attachment by points on boxes survives resizing. A node
names a generator (code) and holds parameter defaults (data); children change
parameters, rarely the generator; symmetry and repetition are counts on a
part.

**Earlier text-to-scene systems** back off to a parent category when they lack
data, and list "face the couch" (fronts) and "the second shelf of the
bookcase" (parts) as unsolved: the knowledge concept entries hold.

## Recommended structure

- Concepts are data entries in the `define: objects:` form, read into one Rust
  type, so built-ins and a scene's definitions are one path; behavior stays a
  closed set of generators and jobs in code, one table of words each.
- Levels: kind (no shape), basic (chair, car), variant (coupe), modifier
  (fastback, convertible, 1960s: entries naming the kinds they apply to).
- An entry is a set of changes: frame, typical size with a range, parts or a
  generator, parameters, parts (add, alter, remove), traits, states; changes
  are set, scale or add.
- Parts are concepts (wheel, leg, seat, door, window), so "chrome wheels" means
  the same on a car, a camper and a cart. A part can be one of several (a
  chair's base: four legs, a pedestal or a sled) and is required, usual or
  optional; counts are one, a pair across an axis, n around, n along.
- One merge: from the root kind to the entry, then borrowed changes (`like`),
  then what the scene said, each value keeping where it came from for the
  report. Inheritance, resemblance, modifiers and `define:` are one function.
- Several parents are ordered: in "sofa bed", sofa owns the frame and parts,
  bed fills what sofa lacks.
- Unknown words fall back in reported steps: the scene's `define:`, library
  words (longest first), the head noun of a compound ("Shetland pony" → pony),
  WordNet kind-of links to the first anchored concept, WordNet's broad noun
  class (animal, artifact, plant, food) as a sized placeholder, the plain
  placeholder.
- WordNet anchors are sense keys, checked by a test against the bundled
  edition; WordNet's hierarchy is never the inheritance hierarchy.

Worked example: wheeled vehicle (kind: body, wheels as a pair along 2, axles;
wheelbase, clearance) → car (basic: about 4.5 × 1.8 × 1.5 m; hood, cabin,
trunk, four doors, windows, headlights) → coupe (variant: two doors, a little
lower) + fastback (modifier: roof runs unbroken to the tail) + 1960s
(modifier: chrome bumpers, round lamps) + "with chrome wheels" (said). Chair,
stool and bench share seat furniture (seat; base of legs, pedestal or sled):
stool changes size and three legs, chair adds a back, bench widens the seat.

## Risks

Each basic concept needing its own generator would sink the cost; shape kinds
and function kinds (toy, weapon) cross-cut; a modifier with no entry for a kind
("a fastback truck") must be reported, not guessed; choosing a word's sense by
rules will sometimes route wrongly (the report shows the route); deep chains
hurt readability; WordNet and Wikidata hold brand names that must not enter
tracer's data.
