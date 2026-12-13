//! Polyhedra (Platonic solids, pyramids, prisms, cubes) and the projected
//! hypercube: vertices, face planes and edges, fitted to a bounding size.

use tracer_render::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Solid {
    Cube,
    Tetrahedron,
    Octahedron,
    Dodecahedron,
    Icosahedron,
    /// `sides`-gon base at the bottom, apex on top.
    Pyramid {
        sides: u32,
    },
    /// `sides`-gon cross-section in the xy plane, extruded along z, one vertex up.
    Prism {
        sides: u32,
    },
}

#[derive(Clone, Debug)]
pub struct Polyhedron {
    pub vertices: Vec<Vec3>,
    /// Outward unit normal and offset: inside where `n · p <= d`.
    pub planes: Vec<(Vec3, f64)>,
    pub edges: Vec<(usize, usize)>,
}

const PHI: f64 = std::f64::consts::GOLDEN_RATIO;

fn signs3(v: [f64; 3]) -> Vec<Vec3> {
    let mut out = Vec::new();
    for sx in [-1.0, 1.0] {
        for sy in [-1.0, 1.0] {
            for sz in [-1.0, 1.0] {
                let p = Vec3::new(v[0] * sx, v[1] * sy, v[2] * sz);
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// All sign variants of the three cyclic permutations of `v`.
fn cyclic(v: [f64; 3]) -> Vec<Vec3> {
    let mut out = Vec::new();
    for p in [[v[0], v[1], v[2]], [v[2], v[0], v[1]], [v[1], v[2], v[0]]] {
        for q in signs3(p) {
            if !out.contains(&q) {
                out.push(q);
            }
        }
    }
    out
}

fn ring(sides: u32, angle0: f64) -> impl Iterator<Item = (f64, f64)> {
    (0..sides).map(move |i| {
        let a = angle0 + std::f64::consts::TAU * i as f64 / sides as f64;
        (a.cos(), a.sin())
    })
}

/// Unit-space vertices and outward face normals (not yet unit length).
fn unit(solid: Solid) -> (Vec<Vec3>, Vec<Vec3>) {
    match solid {
        Solid::Cube => (
            signs3([1.0, 1.0, 1.0]),
            vec![
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(-1.0, 0.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
                Vec3::new(0.0, -1.0, 0.0),
                Vec3::new(0.0, 0.0, 1.0),
                Vec3::new(0.0, 0.0, -1.0),
            ],
        ),
        Solid::Tetrahedron => {
            let v = vec![
                Vec3::new(1.0, 1.0, 1.0),
                Vec3::new(1.0, -1.0, -1.0),
                Vec3::new(-1.0, 1.0, -1.0),
                Vec3::new(-1.0, -1.0, 1.0),
            ];
            let n = v.iter().map(|&p| -p).collect();
            (v, n)
        }
        Solid::Octahedron => (cyclic([1.0, 0.0, 0.0]), signs3([1.0, 1.0, 1.0])),
        Solid::Dodecahedron => {
            let mut v = signs3([1.0, 1.0, 1.0]);
            v.extend(cyclic([0.0, 1.0 / PHI, PHI]));
            (v, cyclic([0.0, PHI, 1.0]))
        }
        Solid::Icosahedron => {
            let mut n = signs3([1.0, 1.0, 1.0]);
            n.extend(cyclic([0.0, PHI, 1.0 / PHI]));
            (cyclic([0.0, 1.0, PHI]), n)
        }
        Solid::Pyramid { sides } => {
            let sides = sides.max(3);
            let base: Vec<Vec3> = ring(sides, std::f64::consts::FRAC_PI_2)
                .map(|(c, s)| Vec3::new(c, -1.0, s))
                .collect();
            let apex = Vec3::new(0.0, 1.0, 0.0);
            let mut normals = vec![Vec3::new(0.0, -1.0, 0.0)];
            for i in 0..base.len() {
                let (a, b) = (base[i], base[(i + 1) % base.len()]);
                let n = (a - apex).cross(b - apex);
                let mid = (a + b + apex) / 3.0;
                normals.push(if n.dot(mid) < 0.0 { -n } else { n });
            }
            let mut v = base;
            v.push(apex);
            (v, normals)
        }
        Solid::Prism { sides } => {
            let sides = sides.max(3);
            let pts: Vec<(f64, f64)> = ring(sides, std::f64::consts::FRAC_PI_2).collect();
            let mut v = Vec::new();
            for z in [-1.0, 1.0] {
                v.extend(pts.iter().map(|&(c, s)| Vec3::new(c, s, z)));
            }
            let mut n = vec![Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 0.0, -1.0)];
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                n.push(Vec3::new(a.0 + b.0, a.1 + b.1, 0.0));
            }
            (v, n)
        }
    }
}

/// Edges: vertex pairs that share at least two faces.
fn edges_from_planes(vertices: &[Vec3], planes: &[(Vec3, f64)]) -> Vec<(usize, usize)> {
    let on: Vec<Vec<usize>> = vertices
        .iter()
        .map(|&v| {
            planes
                .iter()
                .enumerate()
                .filter(|(_, (n, d))| (n.dot(v) - d).abs() < 1e-7 * (1.0 + d.abs()))
                .map(|(i, _)| i)
                .collect()
        })
        .collect();
    let mut edges = Vec::new();
    for i in 0..vertices.len() {
        for j in i + 1..vertices.len() {
            if on[i].iter().filter(|f| on[j].contains(f)).count() >= 2 {
                edges.push((i, j));
            }
        }
    }
    edges
}

/// The solid fitted to a bounding box of `size`, centered at the origin.
pub fn polyhedron(solid: Solid, size: Vec3) -> Polyhedron {
    let (verts, normals) = unit(solid);
    let (lo, hi) = verts.iter().fold(
        (Vec3::splat(f64::INFINITY), Vec3::splat(f64::NEG_INFINITY)),
        |(lo, hi), &v| (lo.min(v), hi.max(v)),
    );
    let center = (lo + hi) * 0.5;
    let extent = hi - lo;
    let k = Vec3::new(size.x / extent.x, size.y / extent.y, size.z / extent.z);
    let vertices: Vec<Vec3> = verts.iter().map(|&v| (v - center) * k).collect();
    let planes: Vec<(Vec3, f64)> = normals
        .iter()
        .map(|&n| {
            let n = Vec3::new(n.x / k.x, n.y / k.y, n.z / k.z).normalized();
            let d = vertices
                .iter()
                .map(|&v| n.dot(v))
                .fold(f64::NEG_INFINITY, f64::max);
            (n, d)
        })
        .collect();
    let edges = edges_from_planes(&vertices, &planes);
    Polyhedron {
        vertices,
        planes,
        edges,
    }
}

/// A tesseract: 16 vertices of the 4D cube, turned by `angle_deg` in the xw
/// and yw planes, seen in perspective from 3 units along w, then fitted to `size`.
pub fn hypercube(angle_deg: f64, size: Vec3) -> (Vec<Vec3>, Vec<(usize, usize)>) {
    let (s1, c1) = angle_deg.to_radians().sin_cos();
    let (s2, c2) = (angle_deg * 0.6).to_radians().sin_cos();
    let mut points = Vec::new();
    for i in 0..16u32 {
        let c = |b: u32| if i & (1 << b) == 0 { -1.0 } else { 1.0 };
        let (x, y, z, w) = (c(0), c(1), c(2), c(3));
        let (x, w) = (x * c1 - w * s1, x * s1 + w * c1);
        let (y, w) = (y * c2 - w * s2, y * s2 + w * c2);
        let f = 3.0 / (3.0 - w);
        points.push(Vec3::new(x * f, y * f, z * f));
    }
    let (lo, hi) = points.iter().fold(
        (Vec3::splat(f64::INFINITY), Vec3::splat(f64::NEG_INFINITY)),
        |(lo, hi), &v| (lo.min(v), hi.max(v)),
    );
    let (center, extent) = ((lo + hi) * 0.5, hi - lo);
    let k = Vec3::new(size.x / extent.x, size.y / extent.y, size.z / extent.z);
    let vertices = points.iter().map(|&p| (p - center) * k).collect();
    let mut edges = Vec::new();
    for i in 0..16usize {
        for b in 0..4 {
            let j = i ^ (1 << b);
            if i < j {
                edges.push((i, j));
            }
        }
    }
    (vertices, edges)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(s: Solid) -> (usize, usize, usize) {
        let p = polyhedron(s, Vec3::splat(1.0));
        (p.vertices.len(), p.edges.len(), p.planes.len())
    }

    #[test]
    fn euler_counts() {
        assert_eq!(counts(Solid::Cube), (8, 12, 6));
        assert_eq!(counts(Solid::Tetrahedron), (4, 6, 4));
        assert_eq!(counts(Solid::Octahedron), (6, 12, 8));
        assert_eq!(counts(Solid::Dodecahedron), (20, 30, 12));
        assert_eq!(counts(Solid::Icosahedron), (12, 30, 20));
        assert_eq!(counts(Solid::Pyramid { sides: 4 }), (5, 8, 5));
        assert_eq!(counts(Solid::Prism { sides: 6 }), (12, 18, 8));
    }

    #[test]
    fn fitted_to_size_and_vertices_on_surface() {
        let p = polyhedron(Solid::Dodecahedron, Vec3::new(2.0, 1.0, 1.0));
        let max_x = p
            .vertices
            .iter()
            .map(|v| v.x)
            .fold(f64::NEG_INFINITY, f64::max);
        assert!((max_x - 1.0).abs() < 1e-9);
        for v in &p.vertices {
            let d = p
                .planes
                .iter()
                .map(|(n, d)| n.dot(*v) - d)
                .fold(f64::NEG_INFINITY, f64::max);
            assert!(d.abs() < 1e-9);
        }
    }

    #[test]
    fn hypercube_has_32_edges() {
        let (v, e) = hypercube(30.0, Vec3::splat(1.0));
        assert_eq!((v.len(), e.len()), (16, 32));
    }
}
