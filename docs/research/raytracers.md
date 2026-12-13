# Survey: open-source renderers and procedural systems

Research done 2026-12-13 by a Fable agent for this project. Tags: **[V]** means
read from a primary source (URL given); **[B]** means background knowledge,
not checked, so treat it as a lead.

Sources that refused automated reads: povray.org and its wiki (403; an MIT
mirror of the 3.7 docs was used), luxcorerender.org (403; search snippets
only), algorithmicbotany.org (DNS failure), yafaray.org docs (404). YafaRay is
background knowledge only.

## Per system

### pbrt-v4: the most relevant single reference
- **Format [V]** (<https://pbrt.org/fileformat-v4>): typed parameters, a current
  transform matrix, `AttributeBegin/End` scoping, named materials,
  `ObjectBegin`/`ObjectInstance` instancing, `Include`/`Import`. Spectra as RGB,
  `blackbody 6500`, wavelength/value pairs, or named data (`metal-Cu-eta`, `glass-BK7`, `stdillum-D65`).
- **Materials [V]:** a small physically separated set: diffuse, conductor
  (eta/k), dielectric (spectral eta), thindielectric, coateddiffuse,
  coatedconductor (random-walk layering, Guo et al. 2018), diffusetransmission,
  hair (melanin), subsurface, mix, interface (null surface that bounds a medium).
- **Transport [V]:** path, volpath, bdpt, mlt, sppm, lightpath. Light sampling
  is uniform, power or BVH (Conty and Kulla 2018); solid-angle sampling for
  triangle and quad lights; optional path regularization
  (<https://pbr-book.org/4ed/Light_Sources/Light_Sampling>).
- **Media [V]:** homogeneous, grids, procedural `cloud`, nanovdb; null-scattering
  delta tracking with a coarse majorant grid walked by DDA
  (<https://pbr-book.org/4ed/Volume_Scattering/Media>).
- **Spectral [V]:** all point-sampled; RGB only at input and output. RGB to
  spectrum is a sigmoid of a quadratic (three coefficients), with separate
  reflectance, unbounded and illuminant cases.
- **Textures [V]:** checkerboard, dots, fbm, marble, windy, wrinkled, mix,
  directionmix, scale.

### Mitsuba 3
- **Format [V]** (<https://mitsuba.readthedocs.io/en/stable/src/key_topics/scene_format.html>):
  everything is a typed plugin (XML or nested dict, which maps directly to
  YAML). It has `id`/`ref` reuse, `include`, `$var` defaults that the command line
  can override, and ordered transform lists.
- **BSDFs [V]:** conductor presets by element (Au, Ag, Cu…), rough variants,
  plastic with a `nonlinear` internal-scattering option, adapters (twosided,
  bumpmap, blend, mask, null).
- **Integrators [V]:** `volpath` is unsuited to spectrally varying extinction;
  `volpathmis` handles colored fog and smoke.
- **Testing [V]** (<https://mitsuba.readthedocs.io/en/stable/src/developer_guide/testing.html>):
  chi-square tests of every sampling routine against its PDF; render tests
  compare to references with a statistical Z-test rather than a pixel diff.

### Blender Cycles and OpenPBR
- **Principled BSDF [V]** (based on OpenPBR): a base (metal, diffuse, subsurface,
  transmission), then thin film, then coat (with absorption tint), then sheen,
  with emission under the coat and a thin-wall mode. Dispersion is given by Abbe number and
  rendered by sampling wavelengths. Thin film takes thickness in nm and an IOR. It
  uses multiscatter GGX and random-walk subsurface.
- **OpenPBR [V]** (<https://academysoftwarefoundation.github.io/OpenPBR/>): a slab
  model with layering and mixing operators, F82-tint metal Fresnel,
  energy-preserving Oren-Nayar, a white-furnace requirement, and Cauchy
  dispersion from an Abbe number (the model this project already uses). It notes
  that spectral renderers can compute thin film from first principles.
- **Sampling [V]:** light tree; path guiding is "not designed for complex caustics".

### Tungsten (Benedikt Bitterli)
- **Transport [V]:** BDPT, progressive photon mapping, PSS-MLT.
- **Format [V]:** JSON with `media`, `bsdfs` and `primitives` arrays. Things are
  referenced by name or defined inline in the same slot. A texture can stand
  in for any scalar (`"albedo": 1` or `{"type": "checker"}`). Transforms are
  `{position, rotation, scale}`; coats nest by reference (`substrate`). **This is the closest existing
  format to a pleasant YAML design.**
- Bitterli's reference scenes are downloaded meshes, which our rules exclude, so
  rebuild the classics from primitives instead.

### appleseed
- [V] Spectral with 31 fixed bands (cannot do sharp dispersion; our
  per-sample wavelength is better), energy-compensated GGX, random-walk
  subsurface, Preetham and Hosek-Wilkie skies, 1,500+ unit tests.

### LuxCoreRender (snippets only)
- Path tracing plus **light tracing for ordinary caustics**, plus a caustic
  cache only for specular-diffuse-specular paths. This hybrid is a cheap first
  caustics solution before full BDPT.
- [B] Flat dotted property keys: easy to generate, tedious to write.

### POV-Ray
- [V] `#declare`/`#local`, `#macro`, functions, `.inc` libraries; **independent
  seeded random streams**, so adding draws to one doesn't move objects placed
  from another. That matters for our determinism rule.
- [V] Isosurfaces need a `max_gradient` bound: too low leaves holes, too high is slow.
- [B] Cautionary: the macro language turned scenes into programs.
- Full keyword inventory: [povray.md](povray.md).

### Embree
- [V] Curves (flat, round, oriented) for hair and grass, user-defined geometry
  callbacks, multi-level instancing, filter callbacks.
- Lessons: a **two-level BVH** (instances over shared geometry) makes
  forests affordable, and user-geometry leaves are how SDFs live in a BVH.
- [B] Binned SAH is the first upgrade from median split.

### Rust projects
- rs_pbrt [V] (pbrt-v3 port, RGB): useful for structuring Rust code, not for spectral design.
- Pyrite [V]: spectral, BDPT, distance-estimated shapes.
- Iris [V]: hero wavelength with Jakob-style upsampling.

### Procedural systems
- **Context Free (CFDG) [V]:** rules expand a start shape; each child's state is
  relative to its parent; recursion ends at a minimum size; ranges such as
  `9..10` add randomness. [B] Weighted alternative rules; a variation code seeds the image.
  This is a clean model for object generators.
- **OpenSCAD [V]:** transforms nest over children; modules take parameters;
  `difference(){a; b; c;}` subtracts everything after the first child. [B] `use` imports
  definitions without running the file. The `#`/`%`/`!` debug modifiers
  (highlight, ghost, isolate) are worth copying.
- **Inigo Quilez SDFs [V]** (<https://iquilezles.org/articles/distfunctions/>): about
  30 exact primitives. Exact operators: rounding, onion, extrusion, revolution,
  rigid transforms, uniform scale. Bound-only: subtraction, intersection, smooth
  blends, non-uniform scale. Twist, bend and displacement break the metric and
  need smaller steps.
- **libfive [V]:** f-rep kernel with robust CSG, blends and warps.
- **Space colonization [V, snippets]:** attraction points mark free space and
  nodes grow toward them, with a kill distance. [B] Pipe-model branch radii.

### Spectral specifics
- **Jakob-Hanika [V]** (<https://rgl.epfl.ch/publications/Jakob2019Spectral>):
  smooth, energy-conserving RGB upsampling that round-trips exactly. The optimizer
  (<https://github.com/mitsuba-renderer/rgb2spec>) is small enough to run
  in our own `build.rs` from CIE data, with no downloaded table.
- **Hero wavelength [V]** (<https://cgg.mff.cuni.cz/~wilkie/Website/EGSR_14.html>):
  one hero wavelength drives sampling, three companions are combined with MIS, and
  dispersive events drop to the hero alone.

## Recommendations by milestone

### M1.5 Structured vocabulary
1. Typed nodes, and every slot accepts a literal, an inline definition or a name
   (Tungsten, Mitsuba). Explicit `define:` names give better errors than YAML anchors.
2. Scalar-or-texture slots: `roughness: 0.2` or `roughness: {pattern: fbm}`.
3. Ordered transform lists plus a `{position, rotation, scale}` shorthand, with
   parent-to-child composition (CFDG, OpenSCAD). Avoid pbrt's stateful matrix.
4. Spectrum vocabulary: rgb, blackbody, wavelength/value pairs, named data
   (Cu, Au, BK7, D65).
5. Instancing with a two-level BVH; binned SAH.
6. OpenSCAD-style CSG (`difference: [a, b, c]`) and `debug: highlight | ghost | only` flags.
7. Named, independent random streams per generator.
8. Includes that import definitions only. No macros or control flow in YAML.
9. Command-line parameter overrides with defaults.

### M2 Prose
10. Lower prose to the same node tree and **emit the resolved YAML**. This gives
    inspectability and golden-file tests.
11. Material names resolve to presets over a small physical set.

### M4 Lighting and materials
12. NEE with MIS first; solid-angle sampling for sphere and quad lights;
    power-weighted light selection; a light BVH once scenes have hundreds of lights.
13. Materials in order: GGX conductor (spectral eta/k), rough dielectric,
    Oren-Nayar, coated diffuse and conductor, thin dielectric (window panes),
    sheen, thin film, with an OpenPBR-style parameter layer on top.
14. Jakob-Hanika upsampling generated in `build.rs`.
15. Hero wavelength (four wavelengths), the largest color-noise win for the least code.
16. Sky: Preetham (closed form) or a single-scattering atmosphere. Hosek-Wilkie
    needs a fitted dataset.
17. **Window blinds are a direct-lighting problem**: NEE toward the sun disc
    handles them; portals help for sky light through openings.

### M5 Media
18. Homogeneous media, then height fog with analytic transmittance; albedo +
    extinction parameters; track the camera's medium; null interface boundaries.
19. Delta tracking with a majorant grid for procedural density; spectral MIS
    once extinction is chromatic.
20. Equiangular sampling with MIS for lights in fog (Kulla and Fajardo 2012).
21. **Visible laser beams**: give the laser a small finite radius and divergence,
    as a thin emissive or scattering volume (photon beams can come later).

### M6 Composite objects and SDFs
22. SDFs as BVH leaves with sphere tracing; track per operator whether the result is
    exact or a bound, and shrink the step factor automatically.
23. Grammar-style generators (CFDG; shape grammars for façades).
24. Trees by space colonization; L-systems for small plants; instanced foliage.
25. Pattern library: fbm, marble, wrinkled, windy, checker, dots, crackle, wood,
    domain warp.

### M7 Figures
26. Curve primitives with a melanin hair BSDF (naturally spectral).
27. Random-walk subsurface for skin, reusing the M5 volume code.
28. Sheen and thin-wall modes for cloth and leaves.

### M8 Advanced transport
29. Order: light tracing, then BDPT, then SPPM or VCM, then PSS-MLT. Light tracing
    alone gives directly viewed prism and water caustics. SmallVCM
    (<https://github.com/SmallVCM/SmallVCM>) is a compact reference.
    Dispersive caustics suit photon methods (one wavelength per photon).

### Testing (start now)
30. White furnace test for every BSDF at every roughness.
31. Chi-square tests of sampling routines.
32. Statistical image comparison against stored references.
33. Cross-integrator agreement.
34. A procedural material-ball smoke-test scene.
35. Analytic checks: sphere-light irradiance, Beer-Lambert through a slab.
36. Cornell-box and Veach-MIS scenes rebuilt from primitives.

## Open questions from the survey
- May small transcribed numeric tables (metal eta/k, CIE matching functions,
  sky coefficients) be committed as Rust source? (Recommended: yes for measured
  physical constants, no for fitted model datasets.)
- May development-only tests compare against pbrt or Mitsuba rendered locally?
