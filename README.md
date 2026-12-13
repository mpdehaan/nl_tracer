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

The language layer starts at M1–M3.

## Try it

```sh
cargo run --release -- render --scene showcase      # writes out/showcase.png
cargo run --release -- render --scene blackbody --spp 512
cargo run --release -- help
cargo test
```
