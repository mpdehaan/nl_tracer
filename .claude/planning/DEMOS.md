# Demos, in the order they become real

A demo is "real" when its prose example (not a structured stand-in) renders an
image people enjoy, with the report listing only invented details and nothing
not understood. Each entry: the example, what it needs that does not exist
yet, and the milestone in `docs/DESIGN.md`. Order follows dependency first,
then how much each demo shows off. Done demos are removed from this list.

**First, the concept path** (`docs/research/concepts.md` §6). Each stage is
built in exact keys first, then prose, and scored by facts with tolerance:

- **R0** fact scorer and blind-set protocol: example 29 scored against itself
  and near misses.
- **R1** the scene model keeps relations, things' own fronts, several
  supports, regions (top, front, end), a solver: stairs of colored blocks, a
  block bridge, example 29 without coordinates.
- **R2** proportions, "same as", hedges as tolerances: stairs from prose.
- **R3** dictionary data, any noun, parts and regions by name, one thing by
  many names, naming, remarks: the user's car description 2.
- **R4** one concept end to end (wheeled vehicle, then car), then stool and
  table with no reader change: car description 1.
- **R5** resemblance ("sort of like a tractor"): car, tractor, and the mix.
- **R6** soft regions (near, next to, around, between): example 02, a mailbox
  near a tree.
- **R7** jointed parts and states: mailbox variations.
- **R8** verbs as small posed scenes: 08 boy and mailbox.

**The compiler rebuild**, in order, each step replacing what it supersedes
(design in `docs/DESIGN.md` §2): 0 honest measures and two bugs (name
collision, missing vocabulary), sibling scenes for blind descriptions; 1 word
classes and the dictionary; 2 one noun-phrase reader for prose and `is:`; 3
phrasing rows by word class, family by family; 4 discourse; 5 relative values
solved in the scene; 6 one relation table; 7 concepts and their merge; 8
resemblance and remarks.

The plan of attack (decided): stairs and the block car (R0–R2), then spaces
(one idea for inside and outside: ground, walls or open sky, openings), then
people and poses (research first: a jointed figure, poses as joint angles
plus contacts), then the boy and the mailbox (R3–R8). The prose reader
becomes its own compiler crate after R1, with R2. Self-study from
descriptions starts once spaces and people exist.

Then the demos below, which the path feeds:

1. **02 relative layout**. Relations shared by prose and exact keys (`on`,
   `left_of`, `behind`, `in_front_of`, `above … by`), pronouns ("its", "it"),
   typical sizes for everyday nouns, "the only light". Table, chair, teapot,
   books, vase and lamp as simple procedural shapes rather than boxes. M2 with
   the first M6 concepts.
2. **26 neon OPEN sign from prose**, matching 27. Text in prose ("a neon sign
   reading OPEN"), "outlined in blue", flooded street words. Then real fonts:
   bundled free single-line fonts for neon, outline fonts for printed text
   (decided: questions 32–34). M2, fonts.
3. **17 camera language**. Lens, aperture, focus and framing words in prose. M2.
4. **04 abstract light**. Haze and participating media, visible beams,
   colored lights through tubes and prisms. M5.
5. **03 ice cube and lasers**. Lasers as beams, fog thicker near the water,
   dispersion through ice, water reflections. M5.
6. **14 rainy street at night**. Street lights, wet ground and puddles (have),
   rain, simple buildings and signs. M4, M6.
7. **07 bedroom**. Interiors: room shells, bed, lamp with a fabric shade,
   blankets and textiles. M4, M6.
8. **05 and 06 office**, vague and detailed. Desks, keyboards, blinds, light
   through blinds (needs better transport for small openings). M6, M8.
9. **16 garden** and **15 snowy forest at sunset**. Plants (research first),
    physical sky and sun, snow. M4, M6.
10. **12 robot** and **13 alien world**. Signed-distance creatures, terrain,
    craters, geysers and smoke. M5, M6.
11. **21 night diner**. Interior seen through glass at night, street corner,
    simple seated figures. M6, M7.
12. **People**: 19 poses, 09 handshake, 08 boy and mailbox, 10 sword fight,
    11 farm animals. Body plans, poses, held objects, clothing (research
    first). M7.
13. **22 swirling night** and **23 impossible waterfall**. Painting styles and
    view-dependent impossible geometry (research first). Stretch goals.

Real today (`make examples` renders them; `examples/exclude.txt` lists the
rest): 01 grid spheres (from prose), 20 shapes and materials, 24 color
temperature, 25 material showcase, 27 neon OPEN sign (structured).
