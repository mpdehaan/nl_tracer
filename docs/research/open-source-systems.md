# What open-source systems teach about building the prose compiler

A study of open-source systems against the compiler design (word classes,
phrases, kinds of meaning, discourse, relative values, the relation solver,
concepts and their merge). Nothing was borrowed; code read is listed in
`CREDITS.md` §3 and documents in §4.

## Lessons by part of the design

**Rule tables and matching** (spaCy's rule matcher, NLTK chunkers, Harper):
collect every match, then settle overlaps with one rule (longest, earliest,
table order) and report the losers, instead of claiming words first come.
Patterns over word classes in flat, non-nested chunks; tails ("of", "with",
"made of") attached in a second step. Where word classes alone cannot decide,
keep the alternatives for later passes. Test the chunk layer itself (sentence
→ expected chunks), not only whole scenes. Harper, a rule-based English
checker in Rust, writes patterns as typed combinator values (sequence,
longest, optional, repeat, spelled numbers) indexed by first word, with a
ladder of three ways to add a rule: a word table row, a pattern, code.

**Measures** (Duckling): values build bottom up through typed productions
(numeral → amount → measure → hedged measure → comparison), each returning a
typed value, never a solved number. Each family of rules sits beside examples
that must parse and examples that must not. Duckling ranks with a trained
classifier; tracer uses a fixed order instead, for determinism.

**Readings and ambiguity** (Attempto Controlled English): function words are a
closed set, content words an open lexicon; every ambiguity is settled by one
published rule (a prepositional phrase attaches to the verb, a relative clause
to the nearest noun); things mentioned under negation, doubt or "every" cannot
be referred to later; the system prints its reading back as a paraphrase.
Grammatical Framework: one typed meaning, many surface forms, so prose and
exact keys are two surfaces of one set of frames, and meaning → canonical
sentence → meaning should round-trip.

**A world model from sentences** (Inform 7, the closest relative): find the
verb before closing noun phrases; protect a name after "called" from being
split; each slot of a sentence decides whether a mention may create a thing
(forbid, allow, mandate); keep only a minimal pronoun model; every fact
carries a certainty and its source sentence, the stronger wins and an equal
contradiction cites both sentences; work in three stages (what things are,
defaults and merges, a read-only check); "every car has four wheels" creates
parts when a car is made, which is how "the wheels" can name parts never
described.

**Reference** (the Stanford multi-pass sieve, Inform 6, Dialog): resolve in
ordered passes from precise to loose (speaker names and aliases, exact phrase,
"X is a Y", head noun with every known modifier, head by kind or a generic
word, a part of something, pronouns and "the one"); a thing keeps everything
said of it; a modifier clash blocks a link ("the blue block" never finds a red
one); mentions starting "a" never look back; salience only breaks ties, as an
ordered comparison, not summed weights; identical members of a set are one
group, never an ambiguity; report runners-up only when a real choice remained.
The sieve's errors were 42% needing real meaning and 29% pronouns: reference
stays imperfect, so every choice is reported.

**Scenes from rules** (Infinigen): a small closed language of relations on
tagged surfaces ("stable against", "supported by") with margins; hard
constraints apart from preferences; solving in support order, each relation
removing freedom; whatever stays free is what the report calls chosen.
ShapeAssembly: parts attach at points in each other's normalized frames, so
shapes survive resizing, with a separate validity pass.

**Data with inheritance** (Cataclysm: DDA, ideas only; the wn package):
write set, scale, add and remove once per kind of value, never per concept;
one rule for lists; abstract entries only to inherit from; removing something
absent is reported; cap chain depth. Compile the dictionary once into a
compact index, pin its edition, and test that every anchor exists; accept a
stem only if the dictionary or lexicon knows it.

**Solving and reporting** (kiwi/Cassowary, SolveSpace, FreeCAD's sketch
solver): constraints carry strengths (required, strong, weak), which are the
ranks said / borrowed / concept default / scene default; a hedge is a weak
target with required bounds; add constraints a sentence at a time so a failure
names its sentence; sort results into redundant, conflicting, gave way and
still free; a remark is a measurement of the result, never driving it ("it is
6.8 times longer than tall").

## The five most important changes to the plan

1. Reference is ordered passes, not one salience score.
2. Each slot decides whether a mention may create a thing; negated or doubted
   things are not referable; an unmatched "the" names a part, else creates.
3. Measures are typed productions that emit relative keys directly; all
   matches are collected and settled by one rule; the verb is found first.
4. Every value carries its source line and rank, with one same-fact rule; the
   solver adds constraints sentence by sentence and classifies the outcome;
   remarks are measured; three stages: what things are, merge, check.
5. Merge operations are written once per kind of value; `explain` prints each
   sentence's reading and each concept setting with its source.

## Risks

Cascades are hard to debug without chunk tests; some attachments need concept
knowledge that comes later, so the chunker must be able to defer; a fixed
order will sometimes pick the wrong reading; summed weights rot; linear
solving stops at rotations, cones and "between", which need propagation plus
a bounded, seeded search; a large concept library's settings become
undiscoverable unless `explain` lists them; no ready Rust reader for Open
English WordNet exists.
