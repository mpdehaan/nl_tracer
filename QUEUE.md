# Work queue

## Open question
89. What next: A landscapes (Fable research on trees and terrain, then a
    "tree" concept with kinds and sizes drawn procedurally, then a landscape
    example for blind description) [recommended]; B finish rebuild steps 3-4
    first; C both, with step 4 folded in. Also held: 67 (fact scorer in tests
    only?), whether the report shows "could also be..." lines.

## Rebuild of the prose compiler (DEMOS.md order)
- [x] 0 measures and bugs
- [x] 1 word classes and dictionary (Open English WordNet)
- [x] 2 noun phrases: parts and wholes, places in a row, "or", comparisons
- [ ] 3 rows by word class (voxel/coordinate descriptions: stairs loose-2, loose-3)
- [ ] 4 discourse: link re-descriptions to things already said (table and
      bridge drawn 2-3 times), tour cursor, negation blocks reference
- [ ] 5 relative values as keys, solved in tracer-scene
- [ ] 6 one relation table
- [ ] 7 concept library and merge (move phrase.rs word tables there, by kind:
      the user's scalability warning; table with legs, tree, mailbox)
- [ ] 8 resemblance: "like X" carries traits over (chessboard alternates)
      and remarks

## Gaps found in step 2
1. Things in a row don't touch ("next to" should usually touch).
2. A group can't rest on another thing (pink/white pair on the purple block).
3. Grid loose-3 fell 142 -> 115 of 148: "each square point".
4. "than" becomes a describing word ("orange metallic than ball").
5. "upright" is still flagged as a thing (dictionary's first sense).
6. Group, middle, ordinal and camera words are still lists in prose.rs.

## Scores at 0edf24b
grid 01: 80/80 exact; loose 143, 142, 115, 148, 81 of 148
stairs 30: same-prose 49, 43, 32 of 53; loose 27, 23, 0 of 53
bridge 31 (blind): 14 of 28; table 32 (blind): 12 of 40

## Later tracks (plan of attack, 69 A)
- spaces (rooms and outdoors as one idea), people and poses (research
  first), the boy and the mailbox; self-study from public-domain artwork
  descriptions from several sources (70 A, 71 A)
- image facts from a per-pixel object record (76 A)
- Nighthawks ladder, scored never tuned (77 A)
- real fonts: single-line fonts for neon, bundled free fonts (32-34)

## Reminders
- Never push unless asked. Research the user asks for runs on Fable.
- Commits are local: d4fa8bf, 6654440, a3f53aa, e58c458, 0edf24b unpushed.

## Idea to weigh (from the user)
- Think of the prose compiler as layers, some of them disambiguation layers:
  each finds the most likely meaning and makes what was said more specific
  than the words gave it (e.g. "a table" -> a four-legged wooden table of
  usual size; "next to" -> touching, on the same support). Fits the
  rebuild's passes (word classes -> phrases -> frames -> discourse ->
  emit); a "most likely meaning" layer between discourse and emit, with
  every choice reported, is the place for concept defaults and best effort.
- The meaning depends on the things: "next to" for blocks means touching;
  for people it never does, it means close, with personal space between.
  So spacing for a relation comes from the concepts involved (a gap per
  kind of thing), not from the preposition alone.
- Taxonomy: "shape" is not a special category; a cube is a kind of object
  just as a tree is, in one hierarchy (thing -> shape -> box -> cube; thing
  -> plant -> tree -> conifer; thing -> furniture -> table). Today
  ShapeWord and NounKind::Shape treat shapes as special; step 7 (concept
  library, docs/research/ontology.md) replaces them with one inheritable
  tree of concepts where shapes are ordinary entries near the top.
- Segmentation: materials may deserve their own crate, and lighting too.
  Soon after trees: a review of modularity and architecture (crate
  boundaries, what lives where, files holding more than one subject),
  brought to the user as a design before any move.
