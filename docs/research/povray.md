# POV-Ray feature inventory

Taken 2026-12-13 from POV-Ray's keyword table
(<https://raw.githubusercontent.com/POV-Ray/povray/master/source/parser/reservedwords.cpp>,
version 3.8 source) and its include directory
(<https://github.com/POV-Ray/povray/tree/master/distribution/include>). The
grouping is ours; (?) marks uncertain classification. povray.org blocks
automated reads, so the 3.7 manual itself was not used.

Used as a coverage checklist for [../LANGUAGE.md](../LANGUAGE.md).

## Shapes
- Finite solids: sphere, box, cylinder, cone, torus, disc, prism, lathe, sor,
  superellipsoid, blob, sphere_sweep, height_field, isosurface, parametric,
  julia_fractal, text, ovus (?)
- Patches and meshes: triangle, smooth_triangle, polygon, bicubic_patch, mesh,
  mesh2; splines (bezier, b, cubic, linear, natural, quadratic); linear_sweep, conic_sweep
- Infinite and polynomial: plane, quadric, cubic, quartic, poly
- CSG and bounding: union, intersection, difference, merge, clipped_by,
  bounded_by, hollow, inverse
- Object modifiers: no_shadow, no_image, no_reflection, no_radiosity,
  double_illuminate, interior_texture

## Transformations
translate, rotate, scale, transform, matrix, vaxis_rotate, vrotate

## Camera
- Types: perspective, orthographic, fisheye, ultra_wide_angle, omnimax,
  panoramic, spherical, cylindrical, mesh_camera
- Options: location, direction, up, right, look_at, angle, sky, focal_point,
  aperture, blur_samples, confidence, variance

## Lights
- light_source, spotlight, area_light, parallel, projected_through, ambient_light
- point_at, radius, falloff, tightness, looks_like, jitter, shadowless,
  fade_distance, fade_power, media_attenuation, media_interaction, light_group

## Textures
- Pigment: color maps; rgb, rgbf, rgbt, rgbft, srgb variants
- Normal: normal_map, bump_map, bump_size, slope_map
- Texture maps: texture_map, material_map, uv_mapping
- Finish: ambient, brilliance, conserve_energy, crand, diffuse, emission,
  fresnel, irid, metallic, phong, phong_size, reflection, reflection_exponent,
  roughness, specular, subsurface
- Interior: ior, dispersion, dispersion_samples, fade_color, fade_distance,
  fade_power, media
- Media: absorption, emission, scattering, density, density_map, method,
  intervals, samples

## Patterns
checker, marble, wood, granite, agate, bozo, brick, crackle, cells, dents,
gradient, hexagon, leopard, onion, pavement, quilted, radial, ripples, spiral1,
spiral2, spotted, waves, wrinkles, bumps, boxed, tiling, function, image_pattern.
Wave shapes: sine, triangle, cubic, scallop, ramp, poly. Modifiers: frequency,
phase, octaves, lambda, omega, turbulence, warp, noise_generator.

## Atmosphere
fog (fog_type, fog_alt, fog_offset), media, sky_sphere, rainbow, background

## Light transport
radiosity (count, error_bound, recursion_limit, pretrace…), photons (spacing,
count, autostop, max_trace_level), global_settings

## Language
declare, local, macro, function, array, dictionary; while, for, if, switch;
include, read, write; rand and seed; math, vector and string functions

## Standard include files
colors.inc, colors_ral.inc, finish.inc, glass.inc, golds.inc, ior.inc,
metals.inc, woods.inc, woodmaps.inc, stones.inc, stones1.inc, stones2.inc,
textures.inc, skies.inc, stars.inc, sunpos.inc, shapes.inc, shapes2.inc,
shapes3.inc, shapesq.inc, transforms.inc, functions.inc, makegrass.inc,
meshmaker.inc, rand.inc, math.inc, arrays.inc, strings.inc, stdcam.inc, rad_def.inc
