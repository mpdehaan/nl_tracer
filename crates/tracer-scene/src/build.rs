//! `World` → render scene. Fills in the camera when the file leaves it out.

use crate::appearance::Appearance;
use crate::report::{Kind, Report};
use crate::solids::{self, Solid};
use crate::world::{CombineOp, Construction, Entity, Focus, Form, Sky, Target, World};
use tracer_render::camera::SENSOR_WIDTH_MM;
use tracer_render::geometry::Aabb;
use tracer_render::{
    CameraSpec, Mat3, RenderSettings, Scene, Sdf, Shape, Spectrum, Transform, Vec3,
};

pub struct Compiled {
    pub scene: Scene,
    pub settings: RenderSettings,
    pub exposure: f64,
}

pub fn compile(w: &World, r: &mut Report) -> Compiled {
    let o = &w.output;
    let aspect = o.width.max(1) as f64 / o.height.max(1) as f64;
    let sky = match &w.sky {
        Sky::None => tracer_render::Sky::Black,
        Sky::Gradient {
            horizon: [hr, hg, hb],
            zenith: [zr, zg, zb],
            brightness,
            ..
        } => tracer_render::Sky::Gradient {
            horizon: Spectrum::Rgb(*hr, *hg, *hb),
            zenith: Spectrum::Rgb(*zr, *zg, *zb),
            intensity: *brightness,
        },
    };
    let camera = camera(w, aspect, r);
    let camera_position = camera.position;
    let mut scene = Scene::new(camera, sky);

    if let Some(g) = &w.ground {
        let m = scene.material(g.appearance.to_material());
        scene.add(
            Shape::Plane {
                point: Vec3::new(0.0, g.height, 0.0),
                normal: Vec3::Y,
            },
            m,
        );
        if let Some((depth, look)) = &g.flooded {
            // A wide slab of water whose bottom sits just under the ground, so
            // the ground is its floor.
            let water = scene.material(look.to_material());
            let reach = 400.0;
            scene.add(
                Shape::Cuboid {
                    min: Vec3::new(-reach, g.height - 0.05, -reach),
                    max: Vec3::new(reach, g.height + depth, reach),
                },
                water,
            );
        }
    }
    let mut b = Builder {
        scene: &mut scene,
        world: w,
        camera: camera_position,
        report: r,
    };
    for e in &w.entities {
        b.add(e, &Transform::IDENTITY, &Appearance::default(), &e.name);
    }
    scene.build();

    let settings = RenderSettings {
        width: o.width,
        height: o.height,
        samples_per_pixel: o.samples,
        max_depth: o.max_depth,
        seed: o.seed,
        clamp: o.clamp,
        denoise: o.denoise,
    };
    Compiled {
        scene,
        settings,
        exposure: o.exposure,
    }
}

/// The shape of a single (non-group) form, as a distance field in its own frame.
fn form_sdf(e: &Entity, r: &mut Report, at: &str) -> Option<Sdf> {
    let s = e.size;
    let sdf = match &e.form {
        Form::Sphere => Sdf::Sphere { radius: s.x / 2.0 },
        Form::Box => Sdf::Box { half: s * 0.5 },
        Form::RoundedBox { corner } => Sdf::RoundBox {
            half: s * 0.5,
            radius: corner.min(s.x.min(s.y).min(s.z) / 2.0),
        },
        Form::Cylinder => Sdf::Cylinder {
            radius: s.x / 2.0,
            half_height: s.y / 2.0,
        },
        Form::Cone { top } => Sdf::Cone {
            bottom: s.x / 2.0,
            top: top / 2.0,
            half_height: s.y / 2.0,
        },
        Form::Torus { tube } => Sdf::Torus {
            major: (s.x - tube) / 2.0,
            minor: tube / 2.0,
        },
        Form::Capsule => {
            let radius = s.x / 2.0;
            let h = (s.y / 2.0 - radius).max(0.0);
            Sdf::Segment {
                a: Vec3::new(0.0, -h, 0.0),
                b: Vec3::new(0.0, h, 0.0),
                radius,
            }
        }
        Form::Polyhedron(solid) => planes_sdf(*solid, s),
        Form::Combine { op, parts, blend } => {
            let children: Vec<Sdf> = parts
                .iter()
                .enumerate()
                .filter_map(|(i, p)| {
                    let child = form_sdf(p, r, &format!("{at}.part {}", i + 1))?;
                    let child = match p.construction {
                        Construction::Hollow { thickness } => Sdf::Shell {
                            inner: Box::new(child),
                            thickness,
                        },
                        _ => child,
                    };
                    match Transform::new(p.linear(), p.center) {
                        Some(t) if t == Transform::IDENTITY => Some(child),
                        Some(t) => Some(Sdf::transformed(t, child)),
                        None => None,
                    }
                })
                .collect();
            match op {
                CombineOp::Union => Sdf::Union(children),
                CombineOp::Difference => Sdf::Difference(children),
                CombineOp::Intersection => Sdf::Intersection(children),
                CombineOp::Blend => Sdf::SmoothUnion {
                    parts: children,
                    blend: *blend,
                },
            }
        }
        Form::Tubes {
            strokes, radius, ..
        } => Sdf::Union(tube_segments(strokes, *radius)),
        Form::Disc | Form::Hypercube { .. } | Form::Group(_) | Form::Spot { .. } => {
            r.push(
                Kind::Warning,
                at,
                format!(
                    "a {} can't be part of a combined shape; left out",
                    e.form.label()
                ),
            );
            return None;
        }
    };
    Some(sdf)
}

/// One capsule per straight piece of each stroke.
fn tube_segments(strokes: &[Vec<Vec3>], radius: f64) -> Vec<Sdf> {
    strokes
        .iter()
        .flat_map(|s| s.windows(2))
        .filter(|w| (w[1] - w[0]).length() > 1e-9)
        .map(|w| Sdf::Segment {
            a: w[0],
            b: w[1],
            radius,
        })
        .collect()
}

fn planes_sdf(solid: Solid, size: Vec3) -> Sdf {
    let p = solids::polyhedron(solid, size);
    let bounds = p.vertices.iter().fold(Aabb::empty(), |b, &v| b.grow(v));
    Sdf::Planes {
        planes: p.planes,
        bounds,
    }
}

struct Builder<'a> {
    scene: &'a mut Scene,
    world: &'a World,
    camera: Vec3,
    report: &'a mut Report,
}

impl Builder<'_> {
    fn material(&mut self, look: &Appearance) -> usize {
        self.scene.material(look.to_material())
    }

    /// Yaw (degrees, in the parent's frame) that turns the object's front (+z) to `target`.
    fn facing_yaw(&mut self, e: &Entity, parent: &Transform, at: &str) -> Option<f64> {
        let target = e.facing.as_ref()?;
        let origin = parent.point_to_world(e.center);
        let dir = match target {
            Target::Point(p) => *p - origin,
            Target::Direction(d) => *d,
            Target::Camera => self.camera - origin,
            Target::Entity(name) => match self.world.entity(name) {
                Some(t) => t.center - origin,
                None => {
                    self.report.push(
                        Kind::Unknown,
                        format!("{at}.facing"),
                        format!("no object named '{name}'"),
                    );
                    return None;
                }
            },
        };
        let local = parent.vector_to_local(dir);
        (local.x != 0.0 || local.z != 0.0).then(|| local.x.atan2(local.z).to_degrees())
    }

    fn add(&mut self, e: &Entity, parent: &Transform, inherited: &Appearance, at: &str) {
        let mut look = inherited.clone();
        look.merge(&e.appearance);
        let yaw = self.facing_yaw(e, parent, at);
        let mut linear = e.orientation.matrix(yaw) * Mat3::scale(e.scale);
        if e.form == Form::Disc && e.size.z > 0.0 && e.size.x > 0.0 {
            // Discs are drawn round; a different depth stretches them into ovals.
            linear = linear * Mat3::scale(Vec3::new(1.0, 1.0, e.size.z / e.size.x));
        }
        let Some(local) = Transform::new(linear, e.center) else {
            self.report
                .push(Kind::Error, at, "a scale of zero flattens it away");
            return;
        };
        let world = local.then(parent);

        if let Form::Group(children) = &e.form {
            for c in children {
                self.add(c, &world, &look, &format!("{at} › {}", c.name));
            }
            return;
        }

        if let Form::Spot { beam, aim } = &e.form {
            let position = world.point_to_world(Vec3::ZERO);
            let direction = match aim {
                None => world.linear * Vec3::new(0.0, -1.0, 0.0),
                Some(Target::Direction(d)) => *d,
                Some(Target::Point(p)) => *p - position,
                Some(Target::Camera) => self.camera - position,
                Some(Target::Entity(name)) => match self.world.entity(name) {
                    Some(t) => t.center - position,
                    None => {
                        self.report.push(
                            Kind::Unknown,
                            format!("{at}.aim"),
                            format!("no object named '{name}'; aimed straight down"),
                        );
                        Vec3::new(0.0, -1.0, 0.0)
                    }
                },
            };
            let direction = if direction.length() < 1e-9 {
                self.report.push(
                    Kind::Warning,
                    format!("{at}.aim"),
                    "aimed at itself; aimed straight down",
                );
                Vec3::new(0.0, -1.0, 0.0)
            } else {
                direction.normalized()
            };
            let m = self.material(&look);
            self.scene
                .add_spot(position, direction, beam / 2.0, beam / 2.0 * 0.6, m);
            // A dark housing just behind the lamp, so the fixture is visible.
            let housing = self.scene.material(tracer_render::Material::Diffuse {
                albedo: Spectrum::Constant(0.05).into(),
            });
            let back = position - direction * 0.1;
            let half = Vec3::splat(0.07);
            self.scene.add(
                Shape::Cuboid {
                    min: back - half,
                    max: back + half,
                },
                housing,
            );
            return;
        }

        if let Form::Tubes {
            strokes, radius, ..
        } = &e.form
        {
            // Separate capsules, so each glowing piece can be sampled as a light.
            let m = self.material(&look);
            for rod in tube_segments(strokes, *radius) {
                self.scene.add_transformed(Shape::sdf(rod), m, Some(world));
            }
            return;
        }

        if e.construction != Construction::EdgesOnly {
            let shape = match (&e.form, e.construction) {
                (Form::Sphere, Construction::Solid) => Some(Shape::Sphere {
                    center: Vec3::ZERO,
                    radius: e.size.x / 2.0,
                }),
                (Form::Box, Construction::Solid) => Some(Shape::Cuboid {
                    min: e.size * -0.5,
                    max: e.size * 0.5,
                }),
                (Form::Disc, _) => Some(Shape::Disc {
                    radius: e.size.x / 2.0,
                }),
                (_, construction) => form_sdf(e, self.report, at).map(|sdf| match construction {
                    Construction::Hollow { thickness } => Shape::sdf(Sdf::Shell {
                        inner: Box::new(sdf),
                        thickness,
                    }),
                    _ => Shape::sdf(sdf),
                }),
            };
            if let Some(shape) = shape {
                let m = self.material(&look);
                self.scene.add_transformed(shape, m, Some(world));
            }
        }

        if let Some(edges) = &e.edges {
            let (vertices, pairs) = match &e.form {
                Form::Box => {
                    let p = solids::polyhedron(Solid::Cube, e.size);
                    (p.vertices, p.edges)
                }
                Form::Polyhedron(s) => {
                    let p = solids::polyhedron(*s, e.size);
                    (p.vertices, p.edges)
                }
                Form::Hypercube { angle } => solids::hypercube(*angle, e.size),
                _ => return,
            };
            let materials: Vec<usize> = if edges.materials.is_empty() {
                vec![self.material(&look)]
            } else {
                edges
                    .materials
                    .clone()
                    .iter()
                    .map(|a| self.material(a))
                    .collect()
            };
            for (k, &(i, j)) in pairs.iter().enumerate() {
                let rod = Sdf::Segment {
                    a: vertices[i],
                    b: vertices[j],
                    radius: edges.thickness / 2.0,
                };
                self.scene.add_transformed(
                    Shape::sdf(rod),
                    materials[k % materials.len()],
                    Some(world),
                );
            }
        }
    }
}

fn resolve(t: &Target, w: &World, at: &str, r: &mut Report) -> Option<Vec3> {
    match t {
        Target::Point(p) => Some(*p),
        Target::Entity(name) => {
            let found = w.entity(name).map(|e| e.center);
            if found.is_none() {
                r.push(Kind::Unknown, at, format!("no object named '{name}'"));
            }
            found
        }
        Target::Direction(_) | Target::Camera => {
            r.push(
                Kind::Warning,
                at,
                "the camera can't aim at a direction or at itself",
            );
            None
        }
    }
}

/// Center and radius of a sphere around every object (ground excluded).
fn bounds(w: &World) -> (Vec3, f64) {
    if w.entities.is_empty() {
        return (Vec3::new(0.0, 0.5, 0.0), 1.0);
    }
    let (lo, hi) = w.entities.iter().map(Entity::placed_bounds).fold(
        (Vec3::splat(f64::INFINITY), Vec3::splat(f64::NEG_INFINITY)),
        |(a, b), (c, d)| (a.min(c), b.max(d)),
    );
    ((lo + hi) * 0.5, ((hi - lo) * 0.5).length().max(0.25))
}

fn camera(w: &World, aspect: f64, r: &mut Report) -> CameraSpec {
    let c = &w.camera;
    let lens = c.lens_mm.unwrap_or_else(|| {
        r.push(Kind::Invented, "camera.lens", "50mm (normal)");
        50.0
    });
    let (center, radius) = bounds(w);
    let look_at = c
        .look_at
        .as_ref()
        .and_then(|t| resolve(t, w, "camera.look_at", r))
        .unwrap_or_else(|| {
            r.push(Kind::Invented, "camera.look_at", "the middle of the scene");
            center
        });
    let position = c.position.unwrap_or_else(|| {
        r.push(
            Kind::Invented,
            "camera.position",
            "in front, a little above, framing everything",
        );
        let half_h = (SENSOR_WIDTH_MM / (2.0 * lens)).atan();
        let half_v = (half_h.tan() / aspect).atan();
        let distance = radius / half_h.min(half_v).sin() * 1.1;
        look_at + Vec3::new(0.0, 0.35, 1.0).normalized() * distance
    });
    let focus_distance = match &c.focus {
        Some(Focus::Distance(d)) => Some(*d),
        Some(Focus::On(t)) => resolve(t, w, "camera.focus", r).map(|p| (p - position).length()),
        None => None,
    };
    CameraSpec {
        position,
        look_at,
        up: Vec3::Y,
        focal_length_mm: lens,
        f_stop: c.f_stop,
        focus_distance,
        roll_deg: c.roll_deg.unwrap_or(0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::Node;

    fn load<'a>(entries: impl IntoIterator<Item = (&'a str, Node)>) -> (World, Report) {
        crate::load::load(&Node::map(entries).to_yaml(), None).unwrap()
    }

    #[test]
    fn compiles_and_frames() {
        let (w, mut r) = load([
            (
                "objects",
                Node::List(vec!["red sphere".into(), "blue cube".into()]),
            ),
            ("sky", "none".into()),
            ("ground", "none".into()),
        ]);
        let c = compile(&w, &mut r);
        assert_eq!(c.scene.primitive_count(), 2);
        assert!(c.scene.camera.position.z > 1.0);
        assert!(r.of(Kind::Invented).any(|e| e.at == "camera.position"));
    }

    #[test]
    fn unknown_camera_target_is_reported() {
        let (w, mut r) = load([
            ("objects", Node::List(vec!["red sphere".into()])),
            ("camera", Node::map([("look_at", "teapot".into())])),
        ]);
        compile(&w, &mut r);
        assert!(r.of(Kind::Unknown).any(|e| e.message.contains("teapot")));
    }

    #[test]
    fn edges_groups_and_combinations_become_primitives() {
        let (w, mut r) = load([
            ("ground", "none".into()),
            (
                "objects",
                Node::List(vec![
                    Node::map([
                        ("is", "a hollow glass cube".into()),
                        (
                            "edges",
                            Node::map([(
                                "materials",
                                Node::List(vec!["red neon".into(), "blue neon".into()]),
                            )]),
                        ),
                    ]),
                    "a wireframe dodecahedron".into(),
                    "a hypercube".into(),
                    Node::map([("group", Node::List(vec!["cylinder".into(), "cone".into()]))]),
                    Node::map([(
                        "difference",
                        Node::List(vec![
                            "sphere".into(),
                            Node::map([("is", "sphere".into()), ("diameter", 0.9.into())]),
                        ]),
                    )]),
                ]),
            ),
        ]);
        let c = compile(&w, &mut r);
        // 1 cube + 12 edges, 30 edges, 32 edges, 2 grouped, 1 combined.
        assert_eq!(c.scene.primitive_count(), 13 + 30 + 32 + 2 + 1, "{r}");
    }
}
