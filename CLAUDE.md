# tracer: project rules

*The prime directive: elegant, simple architecture and clean files, each thing
defined once in its most logical place, with no repetition or bloat.*

Every statement is a must unless marked *should* or *may*. Subjects stand in
order of importance.

## Project

tracer is a physically based (spectral path-tracing) renderer driven by scene
files written in prose, short phrases or exact keys, mixed freely. What words
mean lives in code: a growing library of concepts. Rust: one Cargo workspace,
a crate a layer (`tracer-render` light transport, `tracer-scene` exact keys
and the semantic graph, `tracer-lang` the prose compiler into exact keys,
`tracer-cli` the command). Repository:
`git@github.com:mpdehaan/nl_tracer.git` (remote `origin`).

**Read when the work needs it:** architecture and the catalog of things to
model, `docs/DESIGN.md` (keep it current when decisions change); the scene
language, `docs/LANGUAGE.md`; the order in which demos become real,
`.claude/planning/DEMOS.md`; sources and licenses, `CREDITS.md`; the user's
spec, `examples/`.

## Hard limits

These come before every other rule, whatever the task or a tool permits.

- **GPLv3-or-later.** Only GPLv3-compatible code and dependencies; never
  consult code that is not open source. Keep `CREDITS.md` current in the same
  change: dependencies, algorithms and math adopted (with source), code
  reviewed but not used, and papers read (kept apart from papers cited from
  prior knowledge).
- **No downloaded AI models, neural networks or downloaded assets** (meshes,
  textures, HDRIs). Meaning lives in code; geometry and textures are
  procedural. Free fonts under GPLv3-compatible licenses (OFL, Apache-2.0,
  Ubuntu Font Licence, GPL with font exception, public domain) are allowed as
  data and recorded in CREDITS.md with their license.
- **No trademarks or product names** in code or data, except a file format
  tracer reads or writes, an open-source project, a bundled font by its name,
  and the artworks named as stretch goals in `docs/DESIGN.md`.
- **Paths outside the repository:** use one exactly as the user gave it;
  missing or unreadable, stop and say so, never search for a near name. No
  command reads, writes or lists a path outside the repository without the
  user's confirmation of that path. Standing exceptions: the session
  scratchpad under `/private/tmp` (folders starting `claude`), `~/.claude/`
  (read anything; write only through the memory), and the Cargo registry
  under `~/.cargo/registry` (read, to check a dependency's API or license).
- **Temporary files** go in the session scratchpad, never `/tmp`.
- **No status or plan of work in source control** (what is done or next, a
  record of conversation), except `.claude/planning/DEMOS.md`. A commit
  message says what the code does.
- No new `.claude/` file without the user's agreement.

## How rules work

Every rule is the user's: never change or weaken one without the user's
explicit yes. The user's instruction beats any rule but a hard limit, for that
one act: name the rule set aside. Two rules disagree, or a rule followed to the
letter makes code larger or harder to follow: bring it to the user with the
measured cost. A correction of how Claude works goes into this file under its
subject, never only into memory. Decisions and architecture go into the docs; the rules
change only when the user asks. This file stays under 3,000 words. Follow the
existing architecture and its patterns, and ask whenever a change would make
the code worse.

## Replace, never add beside; define each thing once

New code that replaces old code deletes it in the same change: its types,
tables, readers and tests. What only tests use is obsolete, unless it is the
tests' own code. Before writing a function, type or helper, search the whole
workspace, tests included, for code doing the same work; reuse it, moving it
where every caller reaches it. No second version unless the user chose it.

## Measure

A code design counts the places one new thing is declared. A refactoring
adds no net lines outside tests unless it adds a feature the user asked for.
Line counts are not given in designs, reports or commit messages. Never judge
speed by eye: time renders before and after; a slower change waits for the
user's yes.

## Who decides, asking and telling

The product is the user's: Claude proposes and builds only what the user
approves; the order of steps is Claude's. Nothing a person would notice
(scene-language words and keys, defaults, output) changes without the user's
yes, and every name a person sees is the user's to give. Never ask what is
settled: search the docs and code first, and name what settled it. General
approval accepts each recommended option; state the reading in one line.

Every question, proposal and decision takes the next number of one running
list. Options are capital letters, A the recommended one with a sentence why.
Each question stands alone, with one concrete example and what the user would
see under each option. At most five questions a reply, the highest-level ones,
last, nothing after them; the rest held, named in one line. A reply that
mentions an open question asks it again in full. Answer the user's questions
first; a question or discussion from the user builds nothing that turn; while
a question of Claude's is open, start no other work unless told to continue.
Requests that arrive mid-work are folded in and each confirmed in the report.

Every reply makes sense on its own, in plain American English addressed to
"you", naming things by the words the scene language and the report use. A
report is short, with one example: what was run, each item built or not, what
is visible in the images and what only underneath, gaps,
decisions, and rules caught broken. Never call a feature working when only its
plumbing runs, or good when Claude has not looked at the image.

## The flow of work

A feature or refactoring passes these stages in order, each gate shown in the
conversation; a small fix (lines inside existing functions only) skips 2 and 3.

| Stage | Gate |
| --- | --- |
| 1 Understand | questions answered; the affected example scenes read |
| 2 Find what exists | the reuse list: what is reused, and near matches not reused |
| 3 Design | the design in the reply; the user's yes |
| 4 Build | every agreed item built as described; gaps numbered; replaced code deleted |
| 5 Check | the check passes; affected examples rendered and looked at |
| 6 Commit | files named one by one; message says what the code does |
| 7 Report | each item's state and how it was checked |
| 8 Push | to `origin`, only when the user asks |

**Understand.** Shown one case, look for every other, fix the one shown, and
ask before fixing the others.

**Design.** Design the smallest whole, then check it against the rules. A
design says what a person will write and see, the existing code it builds on,
its files, types and tests, the places one new thing is declared, and one
other way. Where a design repeats for many things (nouns,
materials, lights), one is built end to end and shown before the rest.

**Agents.** A design is written in the main conversation, by a subagent only
when the user asks. An agent *may* do a read-only search or research; its
account is unchecked until its work is checked. Research the user asks for runs on
the Fable model.

**Build.** Every change reviews the code it touches for simplicity, before and
after, and leaves it simpler or brings the user what it found. Build each item
as designed, never a simpler stand-in; what cannot be built yet is a numbered
gap. Reproduce a bug, fix its cause, and add the test that would have caught
it. A fix that fails twice is reported with its cause as far as known. A fix
needing a special case, flag, second path or copy means the design is wrong.
Never work around a rule or check by widening visibility or keeping an old
path open. A mechanical change across three or more files *may* be a script in
the scratchpad that prints its plan first; a scripted text edit asserts that
each anchor matched exactly once (`cargo fmt` reflows code).

**Long runs.** Commit and report each step, then go on; record choices the
rules settle as numbered decisions; set aside only what a question blocks.
After a summary, reread this file's first five subjects.

## The code

**Shape.** A function reads from its names, order and shape, at one level of
detail; meet a shape rule by naming what a person would name, never by cutting
code into pieces. Values that travel together are one type; a yes or no that
is not obviously boolean is a two-value enum or named field; a closed set is an
enum with one table of each value's words and label. Constructors are `new` or
`from_` and its source. Steps that always run together are one function.

**Names.** Code uses the ordinary word a Rust programmer would search for. A
function that acts is a verb and its object; a getter is a bare noun; a yes or
no is `is_`, `has_` or `can_`; a conversion is `to_`, `into_` or `as_`. One
idea has one word everywhere. A comment gives only a reason, unit, source or
constraint the code cannot show.

**Values and words.** A number used as a value is a named constant beside its
owner. Vocabulary (words, synonyms, typical sizes) is data in one table per
concept kind, next to the code that gives it behavior.

**Scenes in code are Rust data.** Code and tests never hold scene YAML (or
any structured text) in string literals: they build scenes as Rust values and
serialize them, except the YAML reader's own tests (`node.rs`). YAML is only the format of files people write (`examples/`)
and of what tracer writes out.

**Structure.** A file holds one subject. Crate boundaries hold:
`tracer-render` knows nothing about words; language → semantic graph
(`tracer-scene`) → render scene, never a shortcut from text to the renderer.
Prose and exact keys produce the same semantic graph.

**Rust.** No `unsafe`; no new macro; no panic on bad input (report it); no new
crate without the user's yes. Conventions: meters, y-up, right-handed;
wavelengths in nm (380–720). **Deterministic:** the same file and seed give
the same image; all randomness goes through `tracer_render::rng::Rng` with
seeds derived from the render seed. Git is the backup: no safety copies.

## Growing the vocabulary

1. Run a scene; read the report (unknown words, ignored phrases, placeholders,
   invented items) or `tracer wishlist`.
2. Add lexicon data for synonyms and names; add Rust code for behavior.
3. Add a test for every new word or phrase (input text → expected
   interpretation).
4. Re-render the affected examples and look at the images.

Never silently drop input: anything not understood appears in the report. Most
new topics (people, clothing, plants, painting styles) are research topics:
research before code, and record sources in CREDITS.md. New ideas from the user
(things to model) go into the catalog in `docs/DESIGN.md` §5a.

## Testing

A test holds what tracer must keep doing for a person (a word's
interpretation, a scene's layout, an image property), at the layer where a
person meets it, beyond the happy path, named for the behavior. A unit test
sits in a `tests` module at the bottom of the file it tests. Renderer tests
are analytic (known answers such as the white furnace) by default; comparisons
with other renderers happen only occasionally, when discussed. Never change a
test just to make it pass: work out what it protected.

## Examples

`examples/` is the user's spec. Add new examples freely; ask before rewording
existing ones. A demo is an image people enjoy: an example that fails to load
or render is fixed first.

## Working economy

While iterating: `cargo check`, the tests of the crates touched, and draft
renders (`make draft SCENE=…`). Full-resolution renders and the
whole check only at a step's end. Look at a handful of images per step, not
after every edit.

## The check

Before committing, once: `make -f Makefile.dev check` (format, clippy with
warnings as errors, every test, a draft render of every example; none may
fail to load). Name files one by one when committing (never `git add -A` or
`git add .`). Never push unless the user asks; then push with
`make -f Makefile.dev push`.

```
make                                   # the user's targets: render, draft, explain, wishlist
make -f Makefile.dev                   # every target, development's included
make -f Makefile.dev check             # "the check"
make -f Makefile.dev loc               # lines of Rust per crate
make draft SCENE=examples/<file>.yml   # quick low-resolution render into out/draft/
```
