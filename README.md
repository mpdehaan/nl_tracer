# tracer

A physically based renderer driven by natural-language scene descriptions.
What words mean lives in code: a growing taxonomy of concepts, generators and
light phenomena. No downloaded AI models or assets.

- Design, decisions and roadmap: [docs/DESIGN.md](docs/DESIGN.md)
- Example scenes (the spec): [examples/](examples/)

## Status

**M0: spectral path tracer.** One wavelength per sample (dispersion is
physical), blackbody and narrow-band emitters, a thin-lens camera with focal
length in mm, f-stop and focus distance, diffuse/metal/glass/plastic
materials, a BVH, deterministic seeded output and PNG files.

**M1: scene files.** Structured YAML (objects, ground, sky, camera, render)
with units, color names and short phrases (`is: a polished gold sphere`). Every
run prints a report of what wasn't understood, what isn't supported yet,
placeholders and invented defaults. Prose is kept and reported until M2 reads it.

## Try it

```sh
cargo run --release -- render examples/18_structured_table.yml   # writes out/18_structured_table.png
cargo run --release -- explain examples/16_garden.yml           # what was understood
cargo run --release -- render --demo showcase
cargo run --release -- render --demo blackbody --spp 512
cargo run --release -- help
cargo test
```
