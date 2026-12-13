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
| rust-stemmers | MIT / BSD-3-Clause | word stems for prose reading (Snowball English) |

Transitive: adler2, arraydeque, autocfg, bitflags, cfg-if, core_detect,
crc32fast, crossbeam-deque/epoch/utils, either, fdeflate, flate2, hashbrown,
hashlink, miniz_oxide, multiversion_no_op, num-traits, proc-macro2, quote,
rayon-core, rustversion, saphyr-parser, scopeguard, simdutf8, syn, thiserror
(+impl): MIT and/or Apache-2.0. ordered-float, simd-adler32: MIT.
foldhash, zlib-rs: Zlib. encoding_rs: (Apache-2.0 OR MIT) AND BSD-3-Clause.
unicode-ident: (MIT OR Apache-2.0) AND Unicode-3.0.

**Bundled data.** Open English WordNet, 2026 edition (CC BY 4.0;
https://github.com/globalwordnet/english-wordnet; McCrae, Rademaker, Bond,
Rudnicka and Fellbaum, "English WordNet 2019 – An Open-Source WordNet for
English", GWC 2019), in `crates/tracer-scene/data/wordnet/`: the release file
as downloaded, and `index.txt` derived from it by
`development/scripts/wordnet_index.py` (words, parts of speech, noun classes,
each noun sense's first hypernym). Read by `crates/tracer-scene/src/dictionary.rs`
to tell English from typos, nouns for physical things, and broader kinds.

## 2. Algorithms and math used

| Where | Method | Source |
|---|---|---|
| `prose/words.rs` | Word stems (English Snowball, the revised Porter stemmer), through the rust-stemmers crate | Porter, "An algorithm for suffix stripping", Program 1980; Porter, "Snowball: A language for stemming algorithms" (snowballstem.org, 2001) |
| `prose/words.rs` | Typo correction by edit distance (insertions, deletions, substitutions, transpositions) against the known vocabulary | Damerau, "A technique for computer detection and correction of spelling errors", CACM 1964; Levenshtein 1966; candidate generation as in Norvig, "How to Write a Spelling Corrector" (essay, 2007) |
| `prose.rs`, `prose/patterns.rs` | Reading prose by filling slots of facts from phrasing tables, with mentions resolved to things met before | slot filling in the spirit of frame-based understanding (Minsky, "A Framework for Representing Knowledge", 1974); the tables and rules are original |
| `render.rs` | Path tracing (Monte Carlo solution of the rendering equation) | Kajiya, "The Rendering Equation", SIGGRAPH 1986 |
| `render.rs` | Multiple importance sampling, power heuristic | Veach & Guibas, "Optimally Combining Sampling Techniques for Monte Carlo Rendering", SIGGRAPH 1995; Veach, PhD thesis, Stanford 1997 |
| `render.rs` | Hero wavelength spectral sampling | Wilkie, Nawaz, Droske, Weidlich, Hanika, "Hero Wavelength Spectral Sampling", EGSR 2014 |
| `render.rs` | R2 low-discrepancy sequence | Martin Roberts, "The Unreasonable Effectiveness of Quasirandom Sequences" (blog, 2018) |
| `render.rs` | Russian roulette path termination | Arvo & Kirk, "Particle Transport and Image Synthesis", SIGGRAPH 1990 |
| `bump.rs` | Bump mapping: shading normals tilted by the gradient of a height field, geometry unchanged | Blinn, "Simulation of Wrinkled Surfaces", SIGGRAPH 1978 |
| `bump.rs` | Value noise and fractal sums of it (fBm) | standard (lattice value noise; fBm as in Musgrave et al., *Texturing & Modeling*) |
| `bump.rs` | Water ripples as a sum of sine waves; brick relief (concave mortar, rounded edges, leaning bricks) | original, from the geometry of the things described |
| `denoise.rs` | Edge-avoiding à-trous wavelet filter guided by normal, depth and surface color, with color demodulation | Dammertz, Sewtz, Hanika & Lensch, "Edge-Avoiding À-Trous Wavelet Transform for Fast Global Illumination Filtering", HPG 2010; demodulation by albedo as in later work (e.g. Schied et al., SVGF, HPG 2017) |
| `render.rs` | Averaging pixel samples weighted by 1 / (1 + brightness), so bright lights get smooth edges | Karis, "High Quality Temporal Supersampling" (SIGGRAPH 2014 course), the same weighting used for anti-aliasing HDR images |
| `render.rs` | Shadow rays that pass through liquid surfaces (Fresnel loss and absorption, bending ignored) | a common production approximation for light under water; standard |
| `render.rs` | Absorption inside a medium (Beer–Lambert law) | standard physics |
| `spectrum.rs` | Absorption spectrum of pure water | Pope & Fry, "Absorption spectrum (380–700 nm) of pure water. II", Applied Optics 1997; Smith & Baker, Applied Optics 1981 (above 700 nm). Values from prior knowledge, rounded; to be checked against the papers |
| `light.rs` | Choosing lights by power over squared distance from the shaded point | a simplified form of the many-light importance used in light hierarchies (e.g. Conty Estevez & Kulla, "Importance Sampling of Many Lights with Adaptive Tree Splitting", HPG 2018); standard |
| `light.rs` | Spotlight with smoothstep falloff between inner and outer cone | standard (as in most renderers and the glTF lights extension) |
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
| `font.rs` | Single-stroke letterforms | original to this project (drawn as polylines and arcs) |
| `font.rs` | Bending path corners into tangent arcs (fillets) | standard geometry |
| `material.rs` | Running-bond brick pattern | standard masonry layout; the idea of a 3D brick pattern is familiar from POV-Ray's `brick` pattern (no POV-Ray code read) |
| `material.rs` | Integer hash for per-brick variation | SplitMix64 finalizer (Steele, Lea, Flood, "Fast Splittable Pseudorandom Number Generators", OOPSLA 2014) |
| `phrase.rs` | Damerau-Levenshtein (optimal string alignment) edit distance | standard (Damerau 1964; Levenshtein 1966) |

## 3. Code reviewed (read, not used)

| What | License | Why |
|---|---|---|
| saphyr 0.4.1 source (`yaml_owned.rs`, `scalar.rs`, `loader.rs`, `lib.rs`) | MIT OR Apache-2.0 | to learn its API |
| POV-Ray `source/parser/reservedwords.cpp` and the `distribution/include` file list | AGPL-3.0 | keyword names only, for the vocabulary survey in `docs/research/povray.md` |

For `docs/research/open-source-systems.md` (lessons only, nothing used):

- Duckling, `Ranking/Rank.hs` (BSD)
- FreeCAD sketcher solver, `src/Mod/Sketcher/App/planegcs/GCS.h` (LGPL-2.1-or-later)
- Inform 7 literate source: linguistics "Verb Phrases", assertions "Refine Parse Tree" and "Anaphoric References", knowledge "Inferences" and "The Model World" (Artistic License 2.0)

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

By the research agent for `docs/research/concepts.md` (marked [R] there):

- Pustejovsky and Krishnaswamy, "VoxML: A Visualization Modeling Language", arXiv 1610.01508
- Coyne and Sproat, "WordsEye: An Automatic Text-to-Scene Conversion System", SIGGRAPH 2001 (paper only; no code)
- Coyne, Bauer and Rambow, "VigNet: Grounding Language in Graphics using Frame Semantics", ACL RELMS 2011
- Wikipedia, "WordNet" and "Structure-mapping theory"
- Open English WordNet license (CC BY 4.0)

Search summaries only, not read: Regier and Carlson 2001; Tversky 1977.

By the research agent for `docs/research/spatial-language.md`:

- Chang, Savva and Manning, "Learning Spatial Knowledge for Text to 3D Scene Generation", EMNLP 2014 (ACL Anthology D14-1217)
- Coyne, Sproat and Hirschberg, "Spatial Relations in Text-to-Scene Conversion", CoSLI 2010
- Platonov and Schubert, "Computational Models for Spatial Prepositions", 2018 (paper only; its code not opened)
- Gapp, "Angle, Distance, Shape, and their Relationship to Projective Relations", CogSci 1995
- Coventry, Prat-Sala and Richards, "The Interplay between Geometry and Function in the Comprehension of Over, Under, Above, and Below", 2001 (abstract and introduction)
- Beller et al., frames of reference, Frontiers in Psychology 2015 (PMC4556973, CC BY)
- PMC3665425 (a summary of the attention vector-sum effects)
- Krishna et al., "Visual Genome", arXiv 1602.07332
- US National Park Service, Audio Description Core Concepts; DCMP Description Key; Cooper Hewitt image description guidelines
- StudioBinder guide to camera shots

Search summaries only: Carlson and Covey 2005; Hund and Plumert 2007; Hund
2010; Coventry and Garrod 2004.

By the research agent for `docs/research/size-shape-parts.md`:

- Mitchell, van Deemter and Reiter, "Applying Machine Learning to the Choice of Size Modifiers", CogSci 2011
- Konkle and Oliva, "Canonical Visual Size for Real-World Objects", 2011 (PMC3408867)
- Stoinski, Perkuhn and Hebart, "THINGSplus", 2024 (PMC10991023; its norms are study-only, no open license)
- Tversky and Hemenway, "Objects, Parts, and Categories", 1984 (pages 172–175)
- Wong et al., "Identifying Concept Libraries from Language about Object Structure", CogSci 2022 (arXiv 2205.05666)
- Clarke, Elsner and Rohde, "Giving Good Directions: Order of Mention", Frontiers in Psychology 2015
- Chen et al., "Text2Shape", arXiv 1803.08495 (its data are study-only)
- Wikipedia, "Geon (psychology)"
- A student corpus study of dimensional adjectives (Carnegie Mellon course page)
- Tabach, arXiv 2605.21827, 2026 (used only for Quirk's degree-word groups)

Search summaries only: Cliff, "Adverbs as Multipliers", 1959; Landau and
Jackendoff 1993; Barrio, Goldstein and Hofman 2016; Language Log on "times
more"; Cimpoi et al. texture words (study-only).

By the research agent for `docs/research/color-light-materials.md`:

- Mylonas and MacDonald, "Augmenting Basic Colour Terms in English", 2015
- Hsieh et al. 2020 (PMC7671860), for Lindsey and Brown 2014
- Wikipedia: "ISCC–NBS system", "Color temperature", "Golden hour", "Three-point lighting", "Low-key lighting", "List of refractive indices"
- W3C CSS Color Module Level 4 (named colors)
- physicallybased.info material values (CC0 1.0); refractiveindex.info (CC0 1.0; Polyanskiy, Sci. Data 11, 94, 2024)
- Serrano et al., "An Intuitive Control Space for Material Appearance", 2016 (arXiv 1806.04950)
- Cimpoi et al., "Describing Textures in the Wild", CVPR 2014 (the 47 words; images study-only)

By the research agent for `docs/research/ontology.md`:

- Global WordNet relation documentation (gwadoc); Open English WordNet repository (CC BY 4.0)
- ConceptNet licensing and relations pages (CC BY-SA 4.0; ideas only)
- Wikipedia: "Cyc", "Upper ontology", "Basic Formal Ontology", "Frame (artificial intelligence)", "Default logic", "Multiple inheritance", "Generative lexicon", "L-system", "CityEngine"
- SUMO repository README
- schema.org terms and ProductModel (CC BY-SA 3.0; ideas only)
- Wikidata membership properties and licensing (CC0)
- Chang et al., "ShapeNet", arXiv 1512.03012, and its terms of use (data non-commercial; not used)
- Mo et al., "PartNet", arXiv 1812.02713 (pages 1–6)
- Jones et al., "ShapeAssembly", arXiv 2009.08026 (pages 1–6)
- Chang et al., "SceneSeer", arXiv 1703.00050
- Visual Genome home page
- Cataclysm: DDA, JSON inheritance documentation (documentation only)
- Infinigen README (BSD-3-Clause)

By the research agent for `docs/research/open-source-systems.md`:

- spaCy rule-based matching guide; NLTK book chapter 7; Duckling README; Attempto Controlled English construction and interpretation rules and APE README; Grammatical Framework tutorial and reference; Link Grammar README
- Inform Designer's Manual §33 (the Inform 6 parser); Dialog manual, "Understanding player input"
- Lee et al., "Deterministic Coreference Resolution Based on Entity-Centric, Precision-Ranked Rules", Computational Linguistics 39(4), 2013
- Raistrick et al., "Infinigen Indoors", arXiv 2406.11824, and "Configuring Infinigen"; ShapeAssembly README and arXiv 2009.08026 abstract
- wn (Python) basic guide; docs.rs pages for the `wordnet-db` and `wn` crates; Cataclysm: DDA JSON inheritance documentation
- kiwisolver guide and API; SolveSpace constraints reference
- Harper README, rule-authoring guide and `expr` documentation; rustling repository page

### Cited from prior knowledge, not re-read

The [P] sources in `docs/research/concepts.md` (frames, prototypes, image
schemas, frames of reference, qualia, structure mapping, spatial semantics).

From the research for spatial language, size and color: Herskovits 1986;
Logan and Sadler 1996; Clark 1973; Fillmore; Talmy 1983; Levinson 2003;
Bierwisch and Lang 1989; Lang 1990, 2001; Dirven and Taylor 1988; Vandeloise;
Hermann and Deutsch 1976; Kennedy 2007; Barner and Snedeker 2008; Quirk et al.
1985; Biederman 1987; Miller and Johnson-Laird 1976; Bhushan, Rao and Lohse
1997; Bagherinezhad et al. 2016; Pellacini et al. 2000; Tamura et al. 1978;
Burley 2012; Wills et al. 2009. From the ontology research: Rosch et al.
1976; Minsky 1974; Reiter 1980; Touretzky; Pustejovsky 1995; Gibson; Müller et
al. 2006; Stiny; Prusinkiewicz and Lindenmayer 1990; ImageNet; DOLCE.

Every paper in section 2 not listed above. The methods are standard and were
implemented from their well-known formulations.
