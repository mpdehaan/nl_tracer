# Credits

tracer is licensed under the GNU General Public License, version 3 or (at
your option) any later version (see `LICENSE`). Everything it uses or draws on must be GPLv3-compatible.

This file keeps four lists apart:

1. **Dependencies**: code linked into the program.
2. **Algorithms and math used**: methods implemented in our own code, with the
   source of each. No code was copied; each was written from the published
   description or formula. Where the source was itself code (for example a
   snippet in an article), its license is noted.
3. **Code reviewed**: source code read to learn an API or survey features. Nothing
   from it is in tracer.
4. **Papers and articles**: what was actually fetched and read during the
   project, kept separate from papers cited from prior knowledge.

Keep this file current: add an entry whenever code is read, a method is
adopted, or a paper is consulted.

## 1. Dependencies (Cargo)

All permissive and GPLv3-compatible. Direct dependencies:

| Crate | License | Use |
|---|---|---|
| rayon | MIT OR Apache-2.0 | parallel rendering |
| png | MIT OR Apache-2.0 | PNG output |
| saphyr | MIT OR Apache-2.0 | YAML parsing |

Transitive: adler2, arraydeque, autocfg, bitflags, cfg-if, core_detect,
crc32fast, crossbeam-deque/epoch/utils, either, fdeflate, flate2, hashbrown,
hashlink, miniz_oxide, multiversion_no_op, num-traits, proc-macro2, quote,
rayon-core, rustversion, saphyr-parser, scopeguard, simdutf8, syn, thiserror
(+impl): MIT and/or Apache-2.0. ordered-float, simd-adler32: MIT.
foldhash, zlib-rs: Zlib. encoding_rs: (Apache-2.0 OR MIT) AND BSD-3-Clause.
unicode-ident: (MIT OR Apache-2.0) AND Unicode-3.0.

## 2. Algorithms and math used

| Where | Method | Source |
|---|---|---|
| `render.rs` | Path tracing (Monte Carlo solution of the rendering equation) | Kajiya, "The Rendering Equation", SIGGRAPH 1986 |
| `render.rs` | Multiple importance sampling, power heuristic | Veach & Guibas, "Optimally Combining Sampling Techniques for Monte Carlo Rendering", SIGGRAPH 1995; Veach, PhD thesis, Stanford 1997 |
| `render.rs` | Hero wavelength spectral sampling | Wilkie, Nawaz, Droske, Weidlich, Hanika, "Hero Wavelength Spectral Sampling", EGSR 2014 |
| `render.rs` | R2 low-discrepancy sequence | Martin Roberts, "The Unreasonable Effectiveness of Quasirandom Sequences" (blog, 2018) |
| `render.rs` | Russian roulette path termination | Arvo & Kirk, "Particle Transport and Image Synthesis", SIGGRAPH 1990 |
| `light.rs` | Uniform cone sampling of spherical lights; area sampling of shapes | Shirley, Wang, Zimmerman, "Monte Carlo Techniques for Direct Lighting Calculations", ACM TOG 1996 |
| `material.rs` | GGX / Trowbridge-Reitz microfacet distribution, Smith masking | Walter, Marschner, Li, Torrance, "Microfacet Models for Refraction through Rough Surfaces", EGSR 2007; Trowbridge & Reitz 1975 |
| `material.rs` | Separable Smith shadowing-masking | Heitz, "Understanding the Masking-Shadowing Function in Microfacet-Based BRDFs", JCGT 2014 |
| `material.rs` | Visible-normal (VNDF) sampling | Heitz, "Sampling the GGX Distribution of Visible Normals", JCGT 2018 |
| `material.rs` | Fresnel approximation | Schlick, "An Inexpensive BRDF Model for Physically-based Rendering", Eurographics 1994 |
| `material.rs` | Lambertian reflection, cosine-weighted hemisphere sampling (Malley's method) | standard |
| `math.rs` | Orthonormal basis from a unit vector | Duff, Burgess, Christensen, Hery, Kensler, Liani, Villemin, "Building an Orthonormal Basis, Revisited", JCGT 2017 |
| `math.rs` | Snell refraction, reflection, 3×3 inverse, Euler rotations | standard |
| `rng.rs` | PCG32 random number generator | O'Neill, "PCG: A Family of Simple Fast Space-Efficient Statistically Good Algorithms for Random Number Generation", 2014 (reference code Apache-2.0; ours written from the paper) |
| `spectrum.rs` | Analytic CIE 1931 color matching functions | Wyman, Sloan, Shirley, "Simple Analytic Approximations to the CIE XYZ Color Matching Functions", JCGT 2013 |
| `spectrum.rs` | Blackbody emission | Planck's law |
| `spectrum.rs` | Dispersion | Cauchy's equation; Abbe number definition (n_d, n_F, n_C) |
| `spectrum.rs` | XYZ → linear sRGB matrix, sRGB transfer curve | IEC 61966-2-1 |
| `spectrum.rs` | Optical constants (BK7, flint, sapphire, diamond, water, ice …) and gas emission lines (neon, sodium, mercury) | measured physical constants (standard references, e.g. Schott data sheets, NIST atomic spectra database values) |
| `output.rs` | Filmic tone curve | Krzysztof Narkowicz, "ACES Filmic Tone Mapping Curve" (blog, 2016); a fitted formula with five constants |
| `geometry.rs` | Ray-box slab test | Kay & Kajiya, "Ray Tracing Complex Scenes", SIGGRAPH 1986 |
| `geometry.rs` | Ray-triangle intersection | Möller & Trumbore, "Fast, Minimum Storage Ray/Triangle Intersection", JGT 1997 |
| `bvh.rs` | Bounding volume hierarchy, median split | standard (Rubin & Whitted 1980; Kay & Kajiya 1986) |
| `camera.rs` | Thin-lens depth of field | standard (Potmesil & Chakravarty 1981; Cook, Porter, Carpenter 1984) |
| `sdf.rs` | Sphere tracing of signed distance fields | Hart, "Sphere Tracing", The Visual Computer 1996 |
| `sdf.rs` | Distance functions: box, rounded box, cylinder, capped cone, torus, capsule; smooth minimum; tetrahedral normal estimate | Inigo Quilez, articles "distance functions", "smooth minimum", "normals for an SDF" (iquilezles.org; article code MIT-licensed). Formulas re-derived and written in Rust |
| `solids.rs` | Platonic solid coordinates (golden ratio), tesseract perspective projection | standard geometry |
| `phrase.rs` | Damerau-Levenshtein (optimal string alignment) edit distance | standard (Damerau 1964; Levenshtein 1966) |

## 3. Code reviewed (read, not used)

| What | License | Why |
|---|---|---|
| saphyr 0.4.1 source (`yaml_owned.rs`, `scalar.rs`, `loader.rs`, `lib.rs`) | MIT OR Apache-2.0 | to learn its API |
| POV-Ray `source/parser/reservedwords.cpp` and the `distribution/include` file list | AGPL-3.0 | keyword names only, for the vocabulary survey in `docs/research/povray.md` |

## 4. Papers and articles

### Fetched and read during the project

By the research agent for `docs/research/raytracers.md` (marked [V] there):

- pbrt-v4 scene file format; *Physically Based Rendering* 4th ed., sections on light sampling and participating media (pbr-book.org)
- Mitsuba 3 docs: scene format, testing
- OpenPBR surface specification
- Inigo Quilez, "distance functions" article
- Jakob & Hanika, "A Low-Dimensional Function Space for Efficient Spectral Upsampling", Eurographics 2019 (project page) and the rgb2spec repository README
- Wilkie et al., "Hero Wavelength Spectral Sampling", EGSR 2014 (project page)
- SmallVCM repository README

### Cited from prior knowledge, not re-read

Every paper in section 2 not listed above. The methods are standard and were
implemented from their well-known formulations.
