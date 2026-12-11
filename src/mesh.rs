//! Mesh building with per-face materials and per-vertex AO baked at build
//! time by casting rays against the mesh's own triangles.

use crate::tuning::*;
use glam::{Vec2, Vec3};
use std::collections::HashMap;

/// Surface pattern the shader derives from world position; see scene.wgsl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Pattern {
    Flat = 0,
    Paint = 1,
    Panel = 2,
    Metal = 3,
    Deck = 4,
    Wood = 5,
    Screen = 6, // glowing, ignores light
    Space = 7,  // shows the starfield behind the station
}

/// A material: base colour plus the pattern that textures it.
#[derive(Clone, Copy, Debug)]
pub struct Look(pub [f32; 3], pub Pattern);

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Debug)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub ao: f32,
    pub pattern: u32,
}

#[derive(Default)]
pub struct MeshData {
    pub verts: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// A cross-section swept along a contour: points (out, y) from bottom to
/// top, where `out` is how far the surface sits outside the contour, and
/// one look per segment between consecutive points. Profiles swept along the
/// same contour must have the same number of points.
pub struct Profile<'a> {
    pub pts: &'a [(f32, f32)],
    pub looks: &'a [Look],
}

impl MeshData {
    fn vert(&mut self, p: Vec3, n: Vec3, look: Look) -> u32 {
        self.verts.push(Vertex { pos: p.into(), normal: n.into(), color: look.0, ao: 1.0, pattern: look.1 as u32 });
        (self.verts.len() - 1) as u32
    }

    /// Quad from four corners in order around its edge.
    pub fn quad(&mut self, c: [Vec3; 4], n: Vec3, look: Look) {
        let i: Vec<u32> = c.iter().map(|&p| self.vert(p, n, look)).collect();
        self.indices.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
    }

    /// Axis-aligned box; `faces` masks which faces are emitted
    /// (order: -x, +x, -y, +y, -z, +z).
    pub fn cuboid_faces(&mut self, lo: Vec3, hi: Vec3, look: Look, faces: [bool; 6]) {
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
                self.quad(c, n, look);
            }
        }
    }

    pub fn cuboid(&mut self, lo: Vec3, hi: Vec3, look: Look) {
        self.cuboid_faces(lo, hi, look, [true; 6]);
    }

    /// Box centred on `c` with full size `s`.
    pub fn block(&mut self, c: Vec3, s: Vec3, color: [f32; 3]) {
        self.cuboid(c - s / 2.0, c + s / 2.0, Look(color, Pattern::Flat));
    }

    /// Upright cylinder standing on `base`.
    pub fn cylinder(&mut self, base: Vec3, r: f32, h: f32, segs: u32, color: [f32; 3]) {
        let look = Look(color, Pattern::Flat);
        let ring = |i: u32| {
            let a = i as f32 / segs as f32 * std::f32::consts::TAU;
            Vec3::new(a.cos(), 0.0, -a.sin())
        };
        let top = base + Vec3::Y * h;
        for i in 0..segs {
            let (d0, d1) = (ring(i), ring(i + 1));
            let a = self.vert(base + d0 * r, d0, look);
            let b = self.vert(base + d1 * r, d1, look);
            let c = self.vert(top + d1 * r, d1, look);
            let d = self.vert(top + d0 * r, d0, look);
            self.indices.extend([a, b, c, a, c, d]);
            for (y, n) in [(top, Vec3::Y), (base, Vec3::NEG_Y)] {
                let c = self.vert(y, n, look);
                let e0 = self.vert(y + d0 * r, n, look);
                let e1 = self.vert(y + d1 * r, n, look);
                self.indices.extend([c, e0, e1]);
            }
        }
    }

    /// Low-poly UV sphere.
    pub fn sphere(&mut self, c: Vec3, r: f32, rings: u32, segs: u32, color: [f32; 3]) {
        let look = Look(color, Pattern::Flat);
        let start = self.verts.len() as u32;
        for i in 0..=rings {
            let phi = i as f32 / rings as f32 * std::f32::consts::PI;
            for j in 0..=segs {
                let th = j as f32 / segs as f32 * std::f32::consts::TAU;
                let n = Vec3::new(phi.sin() * th.cos(), phi.cos(), -phi.sin() * th.sin());
                self.vert(c + n * r, n, look);
            }
        }
        let w = segs + 1;
        for i in 0..rings {
            for j in 0..segs {
                let a = start + i * w + j;
                self.indices.extend([a, a + w, a + w + 1, a, a + w + 1, a + 1]);
            }
        }
    }

    /// Flat disc facing up, centred on the origin.
    pub fn disc(&mut self, r: f32, segs: u32, color: [f32; 3]) {
        let look = Look(color, Pattern::Flat);
        let c = self.vert(Vec3::ZERO, Vec3::Y, look);
        let ring: Vec<u32> = (0..segs)
            .map(|i| {
                let a = i as f32 / segs as f32 * std::f32::consts::TAU;
                self.vert(Vec3::new(a.cos() * r, 0.0, a.sin() * r), Vec3::Y, look)
            })
            .collect();
        for i in 0..ring.len() {
            self.indices.extend([c, ring[i], ring[(i + 1) % ring.len()]]);
        }
    }

    /// Sweep profiles along a closed contour on the plane y = `base`, with
    /// profile heights multiplied by `scale`. The contour runs counter-clockwise
    /// in the (x, z) plane, so each edge's outside is (dz, -dx). `pick(i)` chooses
    /// the profile for edge i. Profiles must match where edges meet at an
    /// angle, and must rise monotonically in y.
    pub fn loft<'a>(&mut self, contour: &[Vec2], base: f32, scale: f32, pick: impl Fn(usize) -> &'a Profile<'a>) {
        let n = contour.len();
        let normal = |i: usize| {
            let d = (contour[(i + 1) % n] - contour[i]).normalize();
            Vec2::new(d.y, -d.x)
        };
        // offset direction at vertex i, scaled so a unit `out` stays a unit
        // distance from both adjacent edges (mitre)
        let mitre = |i: usize| {
            let (a, b) = (normal((i + n - 1) % n), normal(i));
            (a + b) / (1.0 + a.dot(b))
        };
        let at = |c: Vec2, off: Vec2, (out, y): (f32, f32)| {
            let p = c + off * out;
            Vec3::new(p.x, base + y * scale, p.y)
        };
        for i in 0..n {
            let j = (i + 1) % n;
            let prof = pick(i);
            let (m0, m1, en) = (mitre(i), mitre(j), normal(i));
            for k in 0..prof.pts.len() - 1 {
                let (p, q) = (prof.pts[k], prof.pts[k + 1]);
                let fnorm = (Vec3::new(en.x, 0.0, en.y) * (q.1 - p.1) * scale - Vec3::Y * (q.0 - p.0)).normalize_or_zero();
                if fnorm == Vec3::ZERO {
                    continue;
                }
                let c = [at(contour[i], m0, p), at(contour[j], m1, p), at(contour[j], m1, q), at(contour[i], m0, q)];
                self.quad(c, fnorm, prof.looks[k]);
            }
            // where the next edge continues straight with another profile, the
            // bulkier one (more cross-section area outside the contour) is the
            // envelope; fill the step from the other profile out to its reach
            let next = pick(j);
            if std::ptr::eq(prof, next) {
                continue;
            }
            let reach = |p: &Profile| p.pts.iter().map(|q| q.0).fold(f32::MIN, f32::max);
            let area = |p: &Profile| p.pts.windows(2).map(|w| (w[0].0 + w[1].0) / 2.0 * (w[1].1 - w[0].1)).sum::<f32>();
            let d = (contour[j] - contour[i]).normalize();
            let d3 = Vec3::new(d.x, 0.0, d.y);
            let (env, other, facing) = if area(next) >= area(prof) { (next, prof, -d3) } else { (prof, next, d3) };
            let r = reach(env);
            for w in other.pts.windows(2) {
                let (a, b) = (w[0], w[1]);
                if b.1 <= a.1 || (a.0 >= r && b.0 >= r) {
                    continue;
                }
                let c = [at(contour[j], m1, a), at(contour[j], m1, b), at(contour[j], m1, (r, b.1)), at(contour[j], m1, (r, a.1))];
                self.quad(c, facing, env.looks[0]);
            }
        }
    }

    /// Fill a convex contour at height y, inset by the mitred `out`.
    pub fn cap(&mut self, contour: &[Vec2], y: f32, out: f32, look: Look) {
        let n = contour.len();
        let normal = |i: usize| {
            let d = (contour[(i + 1) % n] - contour[i]).normalize();
            Vec2::new(d.y, -d.x)
        };
        let pts: Vec<u32> = (0..n)
            .map(|i| {
                let (a, b) = (normal((i + n - 1) % n), normal(i));
                let p = contour[i] + (a + b) / (1.0 + a.dot(b)) * out;
                self.vert(Vec3::new(p.x, y, p.y), Vec3::Y, look)
            })
            .collect();
        for i in 1..n - 1 {
            self.indices.extend([pts[0], pts[i], pts[i + 1]]);
        }
    }

    pub fn triangles(&self) -> Vec<[Vec3; 3]> {
        self.indices.chunks(3).map(|t| [0, 1, 2].map(|k| Vec3::from(self.verts[t[k] as usize].pos))).collect()
    }

    /// Bake ambient occlusion: the fraction of short hemisphere rays from
    /// each vertex that hit this mesh.
    pub fn bake_ao(self) -> MeshData {
        self.bake_ao_with(&[], None)
    }

    /// Bake against this mesh plus the `extra` triangles. Vertices that
    /// `known` also has (same position and normal) take its value instead.
    /// The work is split across the CPU's threads.
    pub fn bake_ao_with(mut self, extra: &[[Vec3; 3]], known: Option<&MeshData>) -> MeshData {
        let mut tris = self.triangles();
        tris.extend_from_slice(extra);
        let cell = |p: Vec3| (p / AO_RADIUS).floor().as_ivec3();
        let mut grid: HashMap<glam::IVec3, Vec<u32>> = HashMap::new();
        for (ti, t) in tris.iter().enumerate() {
            let (lo, hi) = (cell(t[0].min(t[1]).min(t[2])), cell(t[0].max(t[1]).max(t[2])));
            for x in lo.x..=hi.x {
                for y in lo.y..=hi.y {
                    for z in lo.z..=hi.z {
                        grid.entry(glam::IVec3::new(x, y, z)).or_default().push(ti as u32);
                    }
                }
            }
        }
        let dirs = hemisphere_dirs(AO_RAYS);
        let bounds: Vec<(Vec3, Vec3)> = tris.iter().map(|t| (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]))).collect();
        let occlusion = |o: Vec3, n: Vec3, near: &mut Vec<u32>| {
            let (lo, hi) = (cell(o - AO_RADIUS), cell(o + AO_RADIUS));
            near.clear();
            for x in lo.x..=hi.x {
                for y in lo.y..=hi.y {
                    for z in lo.z..=hi.z {
                        let cands = grid.get(&glam::IVec3::new(x, y, z)).into_iter().flatten();
                        near.extend(cands.filter(|&&ti| {
                            let (a, b) = bounds[ti as usize];
                            (o - o.clamp(a, b)).length() <= AO_RADIUS
                        }));
                    }
                }
            }
            near.sort_unstable();
            near.dedup();
            let (t1, t2) = n.any_orthonormal_pair();
            let hits = dirs
                .iter()
                .filter(|d| {
                    let dir = t1 * d.x + n * d.y + t2 * d.z;
                    near.iter().any(|&ti| ray_tri(o, dir, &tris[ti as usize]))
                })
                .count();
            1.0 - AO_STRENGTH * hits as f32 / dirs.len() as f32
        };

        // vertices of neighbouring faces repeat; bake each (position, normal) once
        let key = |v: &Vertex| [v.pos[0], v.pos[1], v.pos[2], v.normal[0], v.normal[1], v.normal[2]].map(|c| (c * 1000.0).round() as i32);
        let mut done: HashMap<[i32; 6], f32> = known.map_or_else(HashMap::new, |k| k.verts.iter().map(|v| (key(v), v.ao)).collect());
        let mut todo: Vec<([i32; 6], Vec3, Vec3)> = vec![];
        let mut queued = std::collections::HashSet::new();
        for v in &self.verts {
            let k = key(v);
            if !done.contains_key(&k) && queued.insert(k) {
                let n = Vec3::from(v.normal);
                todo.push((k, Vec3::from(v.pos) + n * 1e-3, n));
            }
        }
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let chunk = todo.len().div_ceil(threads).max(1);
        let baked: Vec<f32> = std::thread::scope(|s| {
            let jobs: Vec<_> = todo
                .chunks(chunk)
                .map(|c| {
                    let occlusion = &occlusion;
                    s.spawn(move || {
                        let mut near = vec![];
                        c.iter().map(|&(_, o, n)| occlusion(o, n, &mut near)).collect::<Vec<f32>>()
                    })
                })
                .collect();
            jobs.into_iter().flat_map(|j| j.join().expect("ao thread")).collect()
        });
        done.extend(todo.iter().map(|t| t.0).zip(baked));
        for v in &mut self.verts {
            v.ao = done[&key(v)];
        }
        self
    }
}

/// Möller–Trumbore, hit within (0, AO_RADIUS].
fn ray_tri(o: Vec3, d: Vec3, [a, b, c]: &[Vec3; 3]) -> bool {
    let (e1, e2) = (*b - *a, *c - *a);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-8 {
        return false;
    }
    let s = o - *a;
    let u = s.dot(p) / det;
    let q = s.cross(e1);
    let v = d.dot(q) / det;
    let t = e2.dot(q) / det;
    (0.0..=1.0).contains(&u) && v >= 0.0 && u + v <= 1.0 && t > 1e-4 && t <= AO_RADIUS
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
