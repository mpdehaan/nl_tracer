# Research: concepts, "what things are like"

How tracer can understand descriptions such as the block car in
`/tmp/car.txt` (the user's two descriptions of `examples/29_block_car.yml`):
things with their own front, parts with places and jobs, support,
stand-ins, comparison with a usual version, proportions said against other
things, and resemblance ("it looks almost like an impossible tractor"). No
trained models: knowledge is written data plus WordNet's relations.

Sources are listed at the end, marked [R] read during this research, [S]
search summary only, [P] prior knowledge, not re-read.

## 1. Where the system is heading

Every level of language reduces to one semantic graph, and a solver places it:

- **A graph that keeps relations.** Today `World` (`world.rs`) is already a
  placed scene: no relation, role, frame or record of where a value came from
  survives loading. `docs/DESIGN.md` §2 promises entities, attributes,
  relations and states with a solve step; the code has not caught up.
- **A concept library of what things are like**, not only how to draw them.
- **One table each** of spatial relations, dimension words, and amount and
  hedge words.
- **A deterministic solver** between the graph and the render scene. Each
  constraint carries its rank: said, borrowed by resemblance, a concept's
  default, a scene default. Lower ranks give way on conflict and are reported
  (WordsEye's "tentative" depictors [R]).

**The block car is the coarsest level of detail of a vehicle.** `DESIGN.md`
§5 already has detail levels for figures. If every concept's parts carry a
plainest shape, a place and a job, the same data reads block-car
descriptions, draws any known concept as blocks (better than a pink box), and
gives detailed generators their part names and places later. VoxML keeps
such a primitive per object, a cognitive approximation of its shape [R].

## 2. What the descriptions need

- **Intrinsic front.** "Behind it there is the cab" means toward the car's
  rear. Levinson's frames of reference: intrinsic, relative (viewer),
  absolute [P]. Rule to try: parts of an assembly use the assembly's frame;
  a free thing uses the camera unless its neighbor has a front; the report
  says which.
- **Parts with places and jobs.** Wheels underneath, in pairs, touching the
  ground, joined by axles; headlights on the front face; a cab holds people.
- **Regions of any shape.** "The narrow front", "the face of the block", "the
  end", "the edges", "the front third", "the top".
- **Reference to parts never introduced.** "The wheels" of a car not yet
  described in parts (bridging, Clark [P]).
- **One thing, many nouns.** The base is "the main part", "a long rectangular
  prism", "the red base", "a big long red rectangle", "the block".
- **Naming by the speaker.** "The green block we will call the front."
  Role names are the speaker's: description 1 calls the blue prism the cab,
  the file calls it the windshield.
- **Proportions in one direction**, measured against the thing itself or
  others: "15 times longer than it is tall", "about as long as three cubes",
  "30 percent longer", "1/3 as tall as the face", "the same width". Dimension
  words follow the frame (Bierwisch and Lang [P]).
- **Hedges are tolerances**, not filler: "about", "roughly", "maybe",
  "almost" (Lakoff, "Hedges" [P]). Today `SKIP` (`prose/patterns.rs`) drops
  "about" and "around", and `NOISE` (`prose.rs`) drops "like", "about",
  "around" and "except".
- **Scope, negation and doubt.** "All of these", "these last three pieces",
  "no gap", "doesn't go all the way to the back", "I'm not sure".
- **Remarks versus instructions.** "It seems like it cannot move", "it doesn't
  look right" and the tractor sentence judge what was already described. They
  need their own report group ("noted; changes nothing"), not "not
  understood".
- **Descriptions disagree with the reference and each other.** "15 times
  longer than it is tall" against a base under 7 times; "cube" for the arches;
  "pyramid" for a prism. Exact equality with a reference is the wrong test.

## 3. Representing concepts

### An entry

Organized by Pustejovsky's qualia, which VoxML applies to 3D (its chair:
formal; constitutive seat, back, legs; telic sit in; agentive) [R][P]:

- **Words and anchor**: synonyms and a WordNet sense.
- **Frame**: front, up, long axis.
- **Parts (roles)**: plainest shape, count and pairing, place in the frame,
  contact ("wheels touch the ground"), typical proportion with a range,
  optional or not.
- **Job tags** on parts, a small closed set code gives behavior: supports,
  contains, shelters, grip, seat, opening, rolls, hinge, hitch, emits
  (WordsEye's spatial tags [R] with VoxML's affordances [R]). "In" looks for
  a contains region; "sit" for a seat; "no room to sit" is a check.
- **What it is for**, used only as checks and pose targets.
- **Traits with salience**: defining, typical, incidental (for resemblance).

Entries inherit along tracer's own small hierarchy of kinds (roughly 30–50
written by hand: wheeled vehicle, container, seat furniture, quadruped, tool
with a handle…). This extends the `define: objects:` form `DESIGN.md` §4
chose; there is no second format. Prototypes reduce in practice to typical
values with ranges plus salience (Rosch [P]); "unnatural for a car" is a range
check, not a build instruction.

### Three links from a thing to a concept

| Link | Example | Effect |
|---|---|---|
| is | "a car" | inherits everything; missing parts invented and reported |
| plays a part | "a block as the hood" | keeps its own form; gets the part's place and checks |
| like | "sort of like a tractor" | borrows traits; never identity |

"Made of blocks" chooses the level of detail. Prose emits these as keys and
never works numbers out itself: today `prose.rs` resolves "50% larger than
the gold sphere" to a size, which exact keys cannot say. That direction is to
be reversed, so prose and keys stay one path.

### Vague spatial words

One table: words, key, frame, preferred region, and a typical distance scaled
by the sizes involved (not an absolute gap). `Side::WORDS` in `relation.rs` is
the seed. A vague value is a typical value, a tolerance and a rank; the seed
picks among equally good places, and the choice is reported as invented. No
fuzzy-logic machinery. Readings for "near", "next to", "around", "between", "a
little above": Logan and Sadler, Regier and Carlson, Coventry and Garrod
[P][S].

### Resemblance: the tractor sentence

> It looks almost like an impossible tractor because of the big orange blocks
> and how there isn't a clear place for people to sit inside car.

- **Parts**: a target (the car), a source concept (tractor), a hedge (almost),
  a word denying function (impossible), and grounds (because of …). `like`
  also carries a respect: looks, shape, size, color, works. "The size of
  {thing}" is the one-respect case and folds into it.
- **What carries over**: the source's distinctive traits against the head
  concept, filtered by salience (Tversky's contrast model [S][P]); the hedge
  sets the threshold ("sort of", "almost": defining traits only). Prefer
  relations (rear wheels larger, cab behind a long hood, body high off the
  ground) over attributes like color (Gentner's structure mapping [R][P]).
  Car and tractor share wheeled vehicle's parameters, so differences line up
  cheaply. Traits that do not line up are added only when the sentence
  instructs, and reported.
- **Denied traits** ("no place to sit", "but without") are removed;
  "impossible" runs the source's function checks (a seat; wheels free to
  roll).
- **Two moods**: a remark (this sentence: everything was already described,
  so it adds nothing and only breaks ties among open values) and an
  instruction ("a car that looks sort of like a tractor": it changes values).
- **Precedence**: said, then borrowed, then the head concept's defaults. The
  car stays the head: it owns the parts and the frame.
- **The report shows its reading**, including doubt: whether "because of the
  big orange blocks" explains "tractor" or "impossible" (description 1 said
  the blocks mean "it cannot move").

**Sentences build on each other.** A later sentence names, changes or
completes something said before ("On top of the blue piece…", "it has a
width of 1", "the one beyond is white"), so meaning gathers across the whole
description, not sentence by sentence. **Instructions** ("build this and
place it here", "put a cube on the table", "make the sphere bigger") are a
third mood beside statements and remarks: an instruction states a fact the
same way a statement does, or changes something said before.

**Allusion and metaphor.** People also compare with things that are not in
the picture at all ("a sky like a bruise", "standing like a statue", "a sofa
the size of a car"). The source concept is never drawn; tracer works
backwards from it to traits it can draw (purple and yellow, still, a car's
length) and reports what it took.

The same mechanism defines concepts: "a pickup is like a car with an open box
at the back" is `like` at full strength plus changes, which `expand_template`
in `load.rs` already does for `use:`.

### WordNet's jobs, in order of value

1. Word class and "is this a physical thing", so any noun can be a mention
   (today `noun_kind` in `prose.rs` knows only shape words).
2. Synonyms into concept lookup.
3. Routing a word up its kind-of chain to the nearest written kind ("pickup:
   drawn as a truck").
4. Part names for "the hood", and choosing a sense: prefer the one that is a
   part of something already in the scene.
5. An authoring aid for Claude (glosses, part lists).

It gives part names at best: no count, place, pairing, size or front. Written
entries always win; WordNet has known inconsistencies [R].

## 4. Where today's code will resist

- `world.rs`: no relations, roles, frames or provenance. The pivotal change.
- `relation.rs`: `View` is camera-only; one `on` and one side per thing;
  axis-aligned bounds (wrong for rotated shapes); `TYPICAL_GAP` is an absolute
  0.5 m; placement runs in file order with no solver; `on` takes one support
  though the car's base rests on two cradles.
- `prose.rs`, `prose/patterns.rs`: a new fact is declared in about six places;
  `Draft` is flat with grid fields inline; the phrasing table has grid-specific
  rows (`Corners`, `NotAdjacent`). "Attach to the nearest thing before" will
  fail on two-thing relations and relative clauses; a small noun-phrase and
  preposition chunker is likely needed, tested with near misses that swap the
  two things.
- `load.rs`: `OBJECT_KEYS` is a flat list apart from its readers;
  `read_object` is one long function. Relation keys need a table.
- `tests/paraphrases.rs`: compares positions to two decimals, right for
  example 01, wrong for vague text.
- Docs: `LANGUAGE.md` gives +z as the default front; example 29's car faces
  +x. `DESIGN.md` §10 names crates `tracer-lang` and `tracer-concepts` that do
  not exist.

## 5. Growth and measurement

- **The loop stays**: unknown, report, Claude adds data and a test. WordNet
  routing turns most unknowns into "drawn as the nearest kind". Concepts
  defined by description or by resemblance in `define:` let the user teach
  without Claude. The wishlist ranks what to write next.
- **Data versus code**: words, parts, places, proportions, traits, the
  relation and amount tables are data; job-tag behavior, the solver,
  generators and joints are code.
- **Generality gates**: a new concept is one data entry and its tests, with no
  reader change; track the score a new scene gets on its first try; count
  phrasings that name scene-specific nouns and drive it down.
- **Scoring by facts**: from each `World`, derive qualitative facts (what rests
  on what, contact, order along the assembly's axes, size ratios in buckets,
  alignment, counts, colors) and score precision and recall against the
  reference's facts, hedges widening the buckets. A near miss flips exactly
  one fact (Winston [P]).
- **Blind sets**: the user writes descriptions; half stay unopened until a
  milestone, are scored, then become development files.
- **Images**: each named thing visible, its share of the frame, left-to-right
  order on screen, which face is toward the camera. The user's eye is the
  final judge.

## 6. A staged path

Each stage is built in exact keys first, then prose.

| Stage | Built | Demo or test | Reading |
|---|---|---|---|
| R0 | Fact scorer; blind-set protocol | Example 29 scored against itself and near misses | Winston |
| R1 | Graph keeps relations; assembly frames; several relations per thing; several supports; regions; a solver by propagation along each axis | Stairs and a block bridge; example 29 without coordinates gives the same world | Levinson, Herskovits, WordsEye, Xu et al. |
| R2 | Proportions, measuring in other things, same as, fractions along an axis, amount and hedge table | Stairs from prose; "three times longer than tall" | Bierwisch and Lang, Kennedy, Lakoff |
| R3 | WordNet index; any noun a mention; part and region reference; coreference by description; naming; remarks | Car description 2 (build order, mostly shapes) | WordNet docs, Clark |
| R4 | One concept end to end (wheeled vehicle, then car): parts, tags, block level, checks; then stool, table, block truck with no reader change | "A toy car made of blocks"; description 1 | Pustejovsky, VoxML, Tversky and Hemenway, Biederman, Marr and Nishihara |
| R5 | `like` with respects, hedges, denials, salience; definition by resemblance | Car, tractor, "a car sort of like a tractor"; the tractor report; "looks like an ice cube" | Tversky, Gentner, Markman and Gentner, Rosch |
| R6 | Soft regions (near, next to, around, between, a little above); `in` and `on` by job tags | Example 02; a mailbox near a tree | Logan and Sadler, Regier and Carlson, Coventry and Garrod |
| R7 | Jointed parts and states | Mailbox variations: door open, flag up, on a post, in a row | VoxML |
| R8 | Verbs as small scenes: a held pose plus relations, chosen by what the verb's things are; figures at mannequin level | The boy opens the mailbox and takes the card | VigNet, FrameNet, Levin, Badler |

**Riskiest questions**: whether a deterministic propagate-then-relax solver
lays out under- and over-constrained descriptions well (try it on the car's
roughly 40 constraints in R1); resemblance between unrelated kinds ("a cloud
like a dragon"); choosing word senses without statistics ("cab", "hood",
"block", "face"); authoring cost per concept (measure from R4: if most
concepts need code, the approach fails); whether finding facts without syntax
scales; humans without assets.

**Avoid**: sentence-shaped phrasings for one scene; priors learned from scene
datasets; a general ontology or theorem prover; resolving in prose what keys
cannot say; exact-equality tests for vague text.

## Sources

**[R] Read during this research** (by a research agent; three PDFs):

- Pustejovsky and Krishnaswamy, "VoxML: A Visualization Modeling Language",
  arXiv 1610.01508, pp. 1–6.
- Coyne and Sproat, "WordsEye: An Automatic Text-to-Scene Conversion System",
  SIGGRAPH 2001, pp. 3–8 (the paper only; the system is proprietary and no
  code was consulted).
- Coyne, Bauer and Rambow, "VigNet: Grounding Language in Graphics using Frame
  Semantics", ACL RELMS workshop 2011, pp. 2–6.
- Wikipedia, "WordNet" and "Structure-mapping theory" (through a summarizer).
- Open English WordNet `LICENSE.md`: CC BY 4.0, derived from Princeton
  WordNet, attribution to both.

**[S] Search summaries only**: Regier and Carlson 2001 (attentional vector
sum); Tversky 1977, "Features of Similarity"; Tversky and Hemenway 1984;
license pages for ConceptNet (CC BY-SA 4.0), FrameNet 1.5 (CC BY 3.0) and
VerbNet (custom permissive). Princeton WordNet's own license and format pages
refused the fetch (403); its BSD-style license is unverified here.

**[P] Prior knowledge, not re-read**: Minsky 1974 (frames); Fillmore (frame
semantics); Rosch (prototypes); Lakoff and Johnson (image schemas); Lakoff,
"Hedges" 1973; Talmy (figure and ground); Levinson 2003 (frames of
reference); Herskovits 1986; Pustejovsky 1995 (qualia); Gibson
(affordances); Biederman 1987; Marr and Nishihara 1978; Winston 1975 (near
misses); Gentner 1983; Markman and Gentner; Logan and Sadler 1996; Coventry
and Garrod 2004; Bierwisch and Lang 1989; Kennedy (gradable adjectives);
Clark 1975 (bridging); Xu, Stewart and Fiume 2002; Levin 1993 (verb classes);
Badler (figures); Randell, Cui and Cohn 1992 (RCC-8).

FrameNet, VerbNet and ConceptNet are not on the project's allowed-data list:
their ideas only.
