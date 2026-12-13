# Example scenes

These files are the **spec** and, over time, the **test suite**. They range from
exact coordinates to loose prose. Rewrite them in your own voice: that is the
language the system has to learn.

The format is described in `docs/LANGUAGE.md`. Every file loads and renders;
prose is reported and skipped until M2 reads it. Run `tracer wishlist
examples/*.yml` to see what the examples ask for that isn't built yet.

| File | Exercises |
|---|---|
| 01_grid_spheres.yml | coordinates, grids, units |
| 02_relative_layout.yml | relative placement, no coordinates |
| 03_ice_cube_lasers.yml | dispersion, lasers, height fog, water |
| 04_abstract_light.yml | tubes, prisms, glow, color mixing |
| 05_office_vague.yml | scene-type defaults, almost no detail |
| 06_office_detailed.yml | many objects, uneven detail, light through blinds |
| 07_bedroom.yml | textiles, a draped blanket, warm interior light |
| 08_boy_mailbox.yml | figure, action → pose, held object, coreference |
| 09_handshake.yml | two-figure interaction |
| 10_sword_fight.yml | dynamic poses, held props, contact |
| 11_farm_animals.yml | animals, fur and feathers, counts |
| 12_robot.yml | robot body plan, hard-surface materials |
| 13_alien_world.yml | SDF creature, terrain, geysers, smoke |
| 14_rainy_street_night.yml | cars, road, street lights, signs, wetness, rain |
| 15_snowy_forest_sunset.yml | tree species, snow, sunset sky, moon |
| 16_garden.yml | flowers, foliage, sun, mixed structured and prose |
| 17_camera_language.yml | focal length, aperture, focus target, framing |
| 18_structured_table.yml | M1: fully structured objects, units, camera, report |
| 19_people_poses.yml | poses, affordances (car seat, blanket), mixed detail levels, driveway, fence, TV |
| 20_shapes_and_materials.yml | M1.5: rotation, polyhedra, hypercube, hollow and wireframe, neon edges, CSG bowl and lens, blend, `define:` |
| 21_night_diner.yml | stretch goal: Hopper's *Nighthawks* from prose |
| 22_swirling_night.yml | stretch goal: van Gogh's *The Starry Night*, painterly style |
| 23_impossible_waterfall.yml | stretch goal: Escher's *Waterfall*, impossible geometry, lithograph style |
| 24_color_temperature.yml | the blackbody demo as a scene file |
| 25_material_showcase.yml | the showcase demo as a scene file |
| 26_neon_open_sign.yml | next goal: neon OPEN sign on brick, wet puddle reflection |
| 27_neon_open_sign_structured.yml | the OPEN sign with exact keys: neon text, bent tube outline, brick wall, puddle reflection |
