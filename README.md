# tracer

A physically based renderer driven by natural-language scene descriptions.
What words mean lives in code: a growing taxonomy of concepts, generators and
light phenomena. No downloaded AI models or assets.

- Design, decisions and roadmap: [docs/DESIGN.md](docs/DESIGN.md)
- Scene language (structured keys, phrases and prose): [docs/LANGUAGE.md](docs/LANGUAGE.md)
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

**M1.5: structured vocabulary.** Rotation (yaw/pitch/roll or `[x, y, z]`),
`facing`, `scale`; cylinders, cones, tori, capsules, discs, pyramids, Platonic
solids and a hypercube; hollow and wireframe solids with per-edge materials
(neon edges); `union`/`difference`/`intersection`/`blend`; groups; material
maps with optical materials and dispersion; `define:` for reusable materials
and objects. Misspellings are corrected or answered with "did you mean", and
`tracer wishlist` turns everything not understood into an enhancement request.

## Try it

```sh
cargo run --release -- render examples/18_structured_table.yml   # writes out/18_structured_table.png
cargo run --release -- explain examples/16_garden.yml           # what was understood
cargo run --release -- render examples/20_shapes_and_materials.yml
cargo run --release -- render examples/24_color_temperature.yml  # the blackbody demo as a file
cargo run --release -- wishlist examples/*.yml                   # what the examples still ask for
cargo run --release -- render examples/20_shapes_and_materials.yml --width 320 --height 180 --spp 16  # quick draft
cargo run --release -- help
cargo test
```

## License

GPL-3.0-or-later (see `LICENSE`). Sources, algorithms and papers are listed in `CREDITS.md`.
