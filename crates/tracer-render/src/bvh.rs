//! Bounding volume hierarchy over bounded primitives (median split).
//! A surface-area-heuristic build can replace this when scenes get large.

use crate::geometry::{Aabb, Hit, Primitive};
use crate::math::{Ray, Vec3};

const LEAF_SIZE: usize = 4;

#[derive(Clone, Debug)]
enum Node {
    Leaf {
        bounds: Aabb,
        start: usize,
        count: usize,
    },
    Interior {
        bounds: Aabb,
        left: usize,
        right: usize,
    },
}

impl Node {
    fn bounds(&self) -> &Aabb {
        match self {
            Node::Leaf { bounds, .. } | Node::Interior { bounds, .. } => bounds,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Bvh {
    nodes: Vec<Node>,
    indices: Vec<usize>,
}

impl Bvh {
    /// Every primitive must have bounds.
    pub fn build(prims: &[Primitive]) -> Self {
        let bounds: Vec<Aabb> = prims
            .iter()
            .map(|p| p.bounds().expect("BVH primitive must be bounded"))
            .collect();
        let centroids: Vec<Vec3> = bounds.iter().map(Aabb::centroid).collect();
        let mut bvh = Bvh {
            nodes: Vec::new(),
            indices: (0..prims.len()).collect(),
        };
        if !prims.is_empty() {
            bvh.build_range(&bounds, &centroids, 0, prims.len());
        }
        bvh
    }

    fn build_range(
        &mut self,
        bounds: &[Aabb],
        centroids: &[Vec3],
        start: usize,
        end: usize,
    ) -> usize {
        let range = &mut self.indices[start..end];
        let node_bounds = range
            .iter()
            .fold(Aabb::empty(), |b, &i| b.union(&bounds[i]));
        let centroid_bounds = range
            .iter()
            .fold(Aabb::empty(), |b, &i| b.grow(centroids[i]));
        let (axis, extent) = centroid_bounds.longest_axis();
        let id = self.nodes.len();
        if end - start <= LEAF_SIZE || extent <= 0.0 {
            self.nodes.push(Node::Leaf {
                bounds: node_bounds,
                start,
                count: end - start,
            });
            return id;
        }
        range.sort_unstable_by(|&a, &b| centroids[a][axis].total_cmp(&centroids[b][axis]));
        let mid = start + (end - start) / 2;
        self.nodes.push(Node::Leaf {
            bounds: node_bounds,
            start,
            count: 0,
        });
        let left = self.build_range(bounds, centroids, start, mid);
        let right = self.build_range(bounds, centroids, mid, end);
        self.nodes[id] = Node::Interior {
            bounds: node_bounds,
            left,
            right,
        };
        id
    }

    pub fn intersect(
        &self,
        prims: &[Primitive],
        ray: &Ray,
        tmin: f64,
        mut tmax: f64,
    ) -> Option<Hit> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv_dir = Vec3::new(1.0 / ray.dir.x, 1.0 / ray.dir.y, 1.0 / ray.dir.z);
        let mut stack = [0usize; 64];
        let mut sp = 1;
        let mut best = None;
        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp]];
            if !node.bounds().hit(ray.origin, inv_dir, tmin, tmax) {
                continue;
            }
            match *node {
                Node::Leaf { start, count, .. } => {
                    for &i in &self.indices[start..start + count] {
                        if let Some(h) = prims[i].hit(ray, tmin, tmax) {
                            tmax = h.t;
                            best = Some(h);
                        }
                    }
                }
                Node::Interior { left, right, .. } => {
                    stack[sp] = left;
                    stack[sp + 1] = right;
                    sp += 2;
                }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Shape;
    use crate::rng::Rng;

    #[test]
    fn matches_linear_scan() {
        let mut rng = Rng::new(3, 3);
        let prims: Vec<Primitive> = (0..300)
            .map(|i| {
                Primitive::new(
                    Shape::Sphere {
                        center: (Vec3::new(rng.f64(), rng.f64(), rng.f64()) - Vec3::splat(0.5))
                            * 20.0,
                        radius: 0.1 + rng.f64(),
                    },
                    i,
                )
            })
            .collect();
        let bvh = Bvh::build(&prims);
        for _ in 0..2000 {
            let ray = Ray::new(
                Vec3::new(0.0, 0.0, 30.0),
                (rng.in_unit_sphere() - Vec3::new(0., 0., 2.)).normalized(),
            );
            let linear = prims
                .iter()
                .filter_map(|p| p.hit(&ray, 1e-4, f64::INFINITY))
                .min_by(|a, b| a.t.total_cmp(&b.t));
            let fast = bvh.intersect(&prims, &ray, 1e-4, f64::INFINITY);
            assert_eq!(linear.map(|h| h.material), fast.map(|h| h.material));
        }
    }
}
