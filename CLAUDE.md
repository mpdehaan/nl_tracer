# tracer: project rules

A physically based renderer driven by natural-language scene files. Read
`docs/DESIGN.md` before changing architecture; keep it current when decisions change.

## Hard rules

- **GPLv3-or-later project.** Use only GPLv3-compatible code and dependencies. Keep
  `CREDITS.md` current: dependencies, algorithms and math adopted (with
  source), code reviewed but not used, and papers read (kept apart from papers
  cited from prior knowledge).

- **No downloaded AI models, neural networks or downloaded assets** (meshes,
  textures, fonts, HDRIs). Meaning lives in code; geometry and textures are procedural.
- **Deterministic**: the same file and seed must give the same image. All randomness
  goes through `tracer_render::rng::Rng` with seeds derived from the render seed.
- Conventions: meters, y-up, right-handed; wavelengths in nm (380–720).
- Crate boundaries: `tracer-render` knows nothing about words. Language →
  semantic graph (`tracer-scene`) → render scene. Never shortcut from text to renderer.

## Growing the vocabulary

1. Run a scene; read the report (unknown words, ignored phrases, placeholders, invented items).
2. Add lexicon data for synonyms and names; add Rust code for behavior.
3. Add a test for every new word or phrase (input text → expected interpretation).
4. Re-render the affected examples and look at the images.

Never silently drop input: anything not understood must appear in the report.

## Examples

`examples/` is the user's spec. Add new examples freely; ask before rewording existing ones.

## Before finishing a change

- `cargo test` and `cargo clippy --all-targets` are clean.
- If rendering changed, render the affected demos or examples and look at them.
- New ideas from the user (things to model) go into the catalog in `docs/DESIGN.md` §5a.
