//! Mesh building from primitives, with per-vertex AO baked at build time.

use crate::tuning::*;
use glam::Vec3;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Debug)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub ao: f32,
}

#[derive(Default)]
pub struct MeshData {
    pub verts: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// Owning primitive of each vertex; its own box never occludes it.
    prim: Vec<u32>,
    /// One occluder box per primitive.
    boxes: Vec<(Vec3, Vec3)>,
}

impl MeshData {
    fn begin(&mut self, lo: Vec3, hi: Vec3) -> u32 {
        self.boxes.push((lo, hi));
        (self.boxes.len() - 1) as u32
    }

    fn vert(&mut self, prim: u32, p: Vec3, n: Vec3, c: [f32; 3]) -> u32 {
        self.verts.push(Vertex { pos: p.into(), normal: n.into(), color: c, ao: 1.0 });
        self.prim.push(prim);
        (self.verts.len() - 1) as u32
    }

    /// Quad with corners in counter-clockwise order seen from the front.
    fn quad(&mut self, prim: u32, c: [Vec3; 4], n: Vec3, color: [f32; 3]) {
        let i: Vec<u32> = c.iter().map(|&p| self.vert(prim, p, n, color)).collect();
        self.indices.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
    }

    /// Axis-aligned box; `faces` masks which of the six faces are emitted
    /// (order: -x, +x, -y, +y, -z, +z).
    pub fn cuboid_faces(&mut self, lo: Vec3, hi: Vec3, color: [f32; 3], faces: [bool; 6]) {
        let p = self.begin(lo, hi);
        let v = |x: bool, y: bool, z: bool| {
            Vec3::new(if x { hi.x } else { lo.x }, if y { hi.y } else { lo.y }, if z { hi.z } else { lo.z })
        };
        let (f, t) = (false, true);
        let sides = [
            ([v(f, f, f), v(f, f, t), v(f, t, t), v(f, t, f)], Vec3::NEG_X),
            ([v(t, f, t), v(t, f, f), v(t, t, f), v(t, t, t)], Vec3::X),
            ([v(f, f, f), v(t, f, f), v(t, f, t), v(f, f, t)], Vec3::NEG_Y),
            ([v(f, t, t), v(t, t, t), v(t, t, f), v(f, t, f)], Vec3::Y),
            ([v(t, f, f), v(f, f, f), v(f, t, f), v(t, t, f)], Vec3::NEG_Z),
            ([v(f, f, t), v(t, f, t), v(t, t, t), v(f, t, t)], Vec3::Z),
        ];
        for (i, (c, n)) in sides.into_iter().enumerate() {
            if faces[i] {
                self.quad(p, c, n, color);
            }
        }
    }

    pub fn cuboid(&mut self, lo: Vec3, hi: Vec3, color: [f32; 3]) {
        self.cuboid_faces(lo, hi, color, [true; 6]);
    }

    /// Box centred on `c` with full size `s`.
    pub fn block(&mut self, c: Vec3, s: Vec3, color: [f32; 3]) {
        self.cuboid(c - s / 2.0, c + s / 2.0, color);
    }

    /// Upright cylinder standing on `base`.
    pub fn cylinder(&mut self, base: Vec3, r: f32, h: f32, segs: u32, color: [f32; 3]) {
        let p = self.begin(base - Vec3::new(r, 0.0, r), base + Vec3::new(r, h, r));
        let ring = |i: u32| {
            let a = i as f32 / segs as f32 * std::f32::consts::TAU;
            Vec3::new(a.cos(), 0.0, -a.sin())
        };
        let top = base + Vec3::Y * h;
        for i in 0..segs {
            let (d0, d1) = (ring(i), ring(i + 1));
            let a = self.vert(p, base + d0 * r, d0, color);
            let b = self.vert(p, base + d1 * r, d1, color);
            let c = self.vert(p, top + d1 * r, d1, color);
            let d = self.vert(p, top + d0 * r, d0, color);
            self.indices.extend([a, b, c, a, c, d]);
            let ct = self.vert(p, top, Vec3::Y, color);
            let t0 = self.vert(p, top + d0 * r, Vec3::Y, color);
            let t1 = self.vert(p, top + d1 * r, Vec3::Y, color);
            self.indices.extend([ct, t0, t1]);
            let cb = self.vert(p, base, Vec3::NEG_Y, color);
            let b0 = self.vert(p, base + d0 * r, Vec3::NEG_Y, color);
            let b1 = self.vert(p, base + d1 * r, Vec3::NEG_Y, color);
            self.indices.extend([cb, b1, b0]);
        }
    }

    /// Low-poly UV sphere.
    pub fn sphere(&mut self, c: Vec3, r: f32, rings: u32, segs: u32, color: [f32; 3]) {
        let p = self.begin(c - Vec3::splat(r), c + Vec3::splat(r));
        let start = self.verts.len() as u32;
        for i in 0..=rings {
            let phi = i as f32 / rings as f32 * std::f32::consts::PI;
            for j in 0..=segs {
                let th = j as f32 / segs as f32 * std::f32::consts::TAU;
                let n = Vec3::new(phi.sin() * th.cos(), phi.cos(), -phi.sin() * th.sin());
                self.vert(p, c + n * r, n, color);
            }
        }
        let w = segs + 1;
        for i in 0..rings {
            for j in 0..segs {
                let a = start + i * w + j;
                let (b, cc, d) = (a + w, a + w + 1, a + 1);
                self.indices.extend([a, b, cc, a, cc, d]);
            }
        }
    }

    /// Flat disc facing up, centred on the origin.
    pub fn disc(&mut self, r: f32, segs: u32, color: [f32; 3]) {
        let p = self.begin(Vec3::new(-r, 0.0, -r), Vec3::new(r, 0.0, r));
        let c = self.vert(p, Vec3::ZERO, Vec3::Y, color);
        let ring: Vec<u32> = (0..segs)
            .map(|i| {
                let a = i as f32 / segs as f32 * std::f32::consts::TAU;
                self.vert(p, Vec3::new(a.cos() * r, 0.0, a.sin() * r), Vec3::Y, color)
            })
            .collect();
        for i in 0..segs as usize {
            self.indices.extend([c, ring[i], ring[(i + 1) % ring.len()]]);
        }
    }

    /// Bake ambient occlusion into every vertex by casting rays against the
    /// other primitives' boxes.
    pub fn bake_ao(mut self) -> MeshData {
        let dirs = hemisphere_dirs(AO_RAYS);
        for (i, v) in self.verts.iter_mut().enumerate() {
            let n = Vec3::from(v.normal);
            let o = Vec3::from(v.pos) + n * 0.01;
            let (t1, t2) = n.any_orthonormal_pair();
            let own = self.prim[i] as usize;
            let near: Vec<&(Vec3, Vec3)> = self
                .boxes
                .iter()
                .enumerate()
                .filter(|&(j, b)| j != own && box_dist(o, b) < AO_RADIUS)
                .map(|(_, b)| b)
                .collect();
            if near.is_empty() {
                continue;
            }
            let hits = dirs
                .iter()
                .filter(|d| {
                    let dir = t1 * d.x + n * d.y + t2 * d.z;
                    near.iter().any(|b| ray_box(o, dir, b, AO_RADIUS))
                })
                .count();
            v.ao = 1.0 - AO_STRENGTH * hits as f32 / dirs.len() as f32;
        }
        self
    }
}

fn box_dist(p: Vec3, (lo, hi): &(Vec3, Vec3)) -> f32 {
    (p - p.clamp(*lo, *hi)).length()
}

fn ray_box(o: Vec3, d: Vec3, (lo, hi): &(Vec3, Vec3), max_t: f32) -> bool {
    let inv = d.recip();
    let (a, b) = ((*lo - o) * inv, (*hi - o) * inv);
    let (tmin, tmax) = (a.min(b).max_element(), a.max(b).min_element());
    tmax >= tmin.max(0.0) && tmin <= max_t
}

/// Fixed, evenly spread directions on the upper (+y) hemisphere,
/// cosine-weighted, kept slightly off the horizon.
fn hemisphere_dirs(n: usize) -> Vec<Vec3> {
    let golden = std::f32::consts::PI * (3.0 - 5f32.sqrt());
    (0..n)
        .map(|i| {
            let u = (i as f32 + 0.5) / n as f32;
            let r = u.sqrt() * 0.97;
            let a = i as f32 * golden;
            Vec3::new(r * a.cos(), (1.0 - r * r).sqrt(), r * a.sin())
        })
        .collect()
}
