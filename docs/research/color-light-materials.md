# How people describe color, light, materials and texture

Research for the phrase reader (`tracer-scene/src/phrase.rs`,
`appearance.rs`), lights and the sky. Sources are listed in `CREDITS.md` §4.
Numbers marked *proposed* have no source.

## Color

**How people name colors** (Mylonas & MacDonald 2015; 330 people, 600
samples, 1,166 different words): 53% one word, 42% two, 4% three. The eleven
basic terms were only 29% of answers; lilac and turquoise behave like basic
terms; maroon, tan, teal, ochre, lavender, peach, plum and violet are common.
Naming the same sample twice matched 36% in full but 67% ignoring modifiers:
hue words are stable, modifiers are loose. Peach, teal, lavender and maroon
mark the newest American naming (Lindsey & Brown 2014).

**Modifiers** (the ISCC–NBS system, a US government color-naming standard):
13 basic hues, 16 in-between ones (reddish orange, bluish green, olive brown),
and "-ish" for near-neutrals (pinkish white, bluish gray). Mean lightness and
chroma of its named colors, by modifier (computed from its 267 centers):

| Modifier | L* | C* | reflectance |
| --- | --- | --- | --- |
| very pale | 83 | 13 | 0.62 |
| very light | 81 | 24 | 0.59 |
| pale | 77 | 17 | 0.51 |
| brilliant | 71 | 49 | 0.42 |
| light | 70 | 27 | 0.40 |
| vivid | 58 | 59 | 0.26 |
| strong | 52 | 49 | 0.20 |
| (none) | 52 | 33 | 0.20 |
| grayish | 51 | 17 | 0.19 |
| deep | 38 | 44 | 0.10 |
| dark | 35 | 22 | 0.08 |
| very deep | 18 | 35 | 0.03 |
| very dark | 16 | 19 | 0.02 |

So, against a plain hue: light +18 L*; pale +25 L* at half chroma; dark −17
L* at two thirds chroma; deep −14 L* with more chroma; vivid about 1.8×
chroma; grayish half chroma. Everyday words with no entry (*proposed*):
dusty, muted, dull ≈ grayish; pastel ≈ pale; bright ≈ vivid; rich ≈ deep.
CSS/X11 color names are inconsistent by their own spec's admission (darkgray
is lighter than gray), so they are a list of names, not a model.

## Light

| Source | Kelvin |
| --- | --- |
| match flame | 1,700 |
| candle, sunrise, sunset | 1,850 |
| incandescent lamp | 2,400 |
| studio lamp | 3,200 |
| horizon daylight | 5,000 |
| overcast | 6,500 |
| clear blue sky | 15,000–27,000 |

"Warm" light is 2,700–3,000 K and "cool" above 5,000 K. Golden hour: sun
about 0–6° up, about 3,500 K, long soft shadows; blue hour: sun 3–10° below
the horizon, blue light, no sharp shadows. Three-point lighting: key 30–45° to
the side and above, fill opposite at up to half the key, rim light behind.
Low-key is a key-to-fill ratio near 8:1, high-key near 1:1. Shadow softness is
the light's apparent size: the sun is 0.53° (hard), an overcast sky the whole
dome (no shadows).

## Materials

Measured values (physicallybased.info, CC0; refractiveindex.info, CC0, full
spectral n and k):
- Metals, linear color: gold 1.06 0.77 0.31; silver 0.99 0.99 0.97; copper
  0.93 0.62 0.52; brass 0.91 0.78 0.42; aluminum 0.92 0.92 0.92; iron 0.53
  0.51 0.49; stainless steel 0.67 0.64 0.60; chromium 0.65 0.69 0.70;
  titanium 0.44 0.40 0.36.
- Clear things, index of refraction: water 1.333; ice 1.310; soda-lime glass
  1.52; acrylic 1.49; polycarbonate 1.585; diamond 2.417; fused quartz 1.458;
  flint glass 1.60–1.62; sapphire 1.77; vegetable oil 1.47.
- Others: marble and milk and skin scatter light below the surface; rust is
  not a metal (0.18 0.06 0.02, fully rough); brick 0.26 0.10 0.06, rough;
  concrete 0.51; sand 0.44 0.39 0.23; tire rubber 0.023, roughness 0.7;
  charcoal 0.02; snow 0.85.

**How people see materials** (Serrano et al. 2016; 400 measured materials,
56,000 ratings): rubber-like means dark with no highlight; bright follows
mostly the body color; metallic means strong reflection even head-on; plastic
rises with highlight strength; "rough" does not tell plastics apart. Gloss has
two dimensions (Pellacini et al. 2000, prior knowledge): how strong the
highlight is against the body color, and how sharp reflections are; the same
coat looks glossier on dark paint than on white. Roughness squared makes a
roughness slider look even (Burley 2012).

## Texture and pattern

Texture is felt along coarseness, contrast and directionality first (Tamura
1978); 98 texture words fall along linear vs circular, random vs repetitive,
simple vs intricate (Bhushan et al. 1997). The 47 words of a texture dataset
(Cimpoi et al. 2014, study only) show that pattern words do not imply a
material (veined fits leaves and marble) and that they stack (veined,
stratified and cracked). For the renderer they split four ways:
- relief (changes the surface's shape): bumpy, pitted, grooved, ribbed,
  wrinkled, cracked, porous, scaly, studded, pleated, waffled;
- surface finish (roughness or sheen): rough, smooth, fuzzy, matted, grainy;
- color pattern: striped, banded, checkered, dotted, polka-dotted, plaid,
  paisley, zigzag, marbled, veined, flecked, freckled, blotchy, stained;
- woven structure (both): woven, knitted, braided, meshed, lacy, honeycombed,
  perforated.

## Phrasings to cover

Color: "a red ball", "light blue", "bright yellow", "dull red", "pale pink",
"deep purple", "very dark brown", "greenish", "bluish green", "blue-green",
"sky blue", "brick red", "a salmon wall", "red like a fire engine",
"cream-colored", "sort of orange", "almost black", "off-white", "navy", "teal",
"a warm gray", "dusty rose", "pastel green", "neon pink", "black and white
tiles", "a white mug with a blue rim", "a darker shade of blue", "white with a
hint of yellow", "faded red paint". Light: "lit from the left", "backlit by
the window", "lit from above", "by candlelight", "at golden hour", "at dusk",
"under an overcast sky", "warm light", "harsh sunlight", "long shadows",
"dimly lit", "glows faintly green", "a rim light", "low-key", "a shaft of
light", "a spotlight on the vase", "light streaming through the window", "in
silhouette", "bathed in red light", "by moonlight". Material: "a wooden
table", "a bowl made of glass", "a steel pipe", "oak", "polished brass",
"brushed aluminum", "matte black", "painted white", "gold-plated", "rusty",
"weathered wood", "tarnished silver", "frosted glass", "smoked glass",
"mirror-like", "a metallic blue car", "wet pavement", "looks like plastic",
"waxy", "a velvet curtain". Texture: "a rough stone wall", "bumpy", "a
checkered floor", "wide red and white stripes", "fine grain", "veined marble".

## What this means for tracer

1. Color modifiers become lightness and chroma shifts from the table above,
   applied to the hue's spectrum; hue words are matched strictly, modifiers
   loosely.
2. Light words set color temperature, direction and the light's apparent size
   (hard or soft), and time-of-day words set the sun and sky together.
3. "Shiny" moves two settings: highlight strength and sharpness.
4. Measured metal colors and indices come from the CC0 sources, recorded in
   `CREDITS.md`.
5. Texture words go to one of four places: relief, finish, color pattern, or
   woven structure, and can stack.
