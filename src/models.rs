//! All models, generated in code: station geometry per floor, character
//! rigs with their poses, pickups, projectiles and blob shadows.

use crate::level::{floor_y, Level, Tile};
use crate::mesh::{Look, MeshData, Pattern, Profile, Vertex};
use crate::props;
use crate::palette as pal;
use crate::tuning::*;
use glam::{IVec2, Mat4, Vec2, Vec3};
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, Debug)]
pub struct MeshId {
    pub first_index: u32,
    pub index_count: u32,
    pub base_vertex: i32,
}

/// Every mesh lives in one shared vertex/index buffer.
#[derive(Default)]
pub struct MeshStore {
    pub verts: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshStore {
    pub fn add(&mut self, m: MeshData) -> MeshId {
        let id = MeshId {
            first_index: self.indices.len() as u32,
            index_count: m.indices.len() as u32,
            base_vertex: self.verts.len() as i32,
        };
        self.verts.extend(m.verts);
        self.indices.extend(m.indices);
        id
    }

    fn build(&mut self, f: impl FnOnce(&mut MeshData)) -> MeshId {
        let mut m = MeshData::default();
        f(&mut m);
        self.add(m.bake_ao())
    }
}

/// One rigid part of a character. Its mesh is modelled around its pivot;
/// `offset` places the pivot relative to the parent's pivot.
pub struct Part {
    pub mesh: MeshId,
    pub parent: Option<usize>,
    pub offset: Vec3,
}

pub type Rig = Vec<Part>;

pub struct Models {
    /// Per floor: walls cut at WALL_HEIGHT (the floor you're on) and full
    /// height up to the floor above (floors below you).
    pub floors_cut: Vec<MeshId>,
    pub floors_full: Vec<MeshId>,
    /// One mesh per breakable prop, indexed like `level.props`.
    pub crates: Vec<Option<MeshId>>,
    pub player: Rig,
    pub charger: Rig,
    pub drone: Rig,
    pub player_shot: MeshId,
    pub enemy_shot: MeshId,
    pub bolt: MeshId,
    pub ammo: [MeshId; 2],
    pub bomb: MeshId,
    pub explosion: MeshId,
    pub shadow: MeshId,
    /// Flat 1x1 bars on the ground plane, running from z = 0 to 1:
    /// [move mark, move mark at full speed, aim line, aim line firing].
    pub bars: [MeshId; 4],
    pub debris: MeshId,
    pub shuttle: MeshId,
    pub ramp: MeshId,
}

// Part indices used by the pose functions.
pub const TORSO: usize = 0;
pub const LEG_L: usize = 2;
pub const LEG_R: usize = 3;
pub const ARM_L: usize = 4;
pub const ARM_R: usize = 5;

pub fn build(level: &Level, store: &mut MeshStore) -> Models {
    let full: Vec<MeshData> = (0..level.floors.len()).map(|f| floor_mesh(level, f, FLOOR_SPACING - SLAB_THICKNESS)).collect();
    // crates are separate so they can disappear; they are shaded by the
    // static geometry around them (only what's within AO reach), which is
    // baked without them
    let floor_tris: Vec<Vec<[Vec3; 3]>> = full.iter().map(|m| m.triangles()).collect();
    let crates = level
        .props
        .iter()
        .map(|p| {
            p.breakable().then(|| {
                let mut m = MeshData::default();
                props::build(&mut m, p, floor_y(p.floor));
                let pts = m.verts.iter().map(|v| Vec3::from(v.pos));
                let (lo, hi) = pts.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), q| (lo.min(q), hi.max(q)));
                let (lo, hi) = (lo - AO_RADIUS, hi + AO_RADIUS);
                let near: Vec<[Vec3; 3]> = floor_tris[p.floor]
                    .iter()
                    .filter(|t| t.iter().fold(Vec3::MAX, |a, &q| a.min(q)).cmple(hi).all() && t.iter().fold(Vec3::MIN, |a, &q| a.max(q)).cmpge(lo).all())
                    .copied()
                    .collect();
                store.add(m.bake_ao_with(&near, None))
            })
        })
        .collect();
    // the cut floors are the full ones with the walls stopped short, so
    // they share the full floors' values below the cut
    let full: Vec<MeshData> = full.into_iter().map(|m| m.bake_ao()).collect();
    let floors_cut = (0..level.floors.len()).map(|f| store.add(floor_mesh(level, f, WALL_HEIGHT).bake_ao_with(&[], Some(&full[f])))).collect();
    let floors_full = full.into_iter().map(|m| store.add(m)).collect();
    let mut part = |parent, offset, f: &dyn Fn(&mut MeshData)| Part { mesh: store.build(f), parent, offset };

    // Player: forward is +z, right is -x.
    let player = vec![
        part(None, Vec3::new(0.0, 0.5, 0.0), &|m| {
            m.block(Vec3::new(0.0, 0.22, 0.0), Vec3::new(0.42, 0.44, 0.28), pal::PLAYER_BODY);
            m.block(Vec3::new(0.0, 0.25, -0.2), Vec3::new(0.3, 0.32, 0.14), pal::METAL); // backpack
        }),
        part(Some(TORSO), Vec3::new(0.0, 0.44, 0.0), &|m| {
            m.sphere(Vec3::new(0.0, 0.16, 0.0), 0.18, 4, 8, pal::PLAYER_SKIN);
            m.block(Vec3::new(0.0, 0.2, 0.15), Vec3::new(0.26, 0.08, 0.06), pal::EYE); // visor
        }),
        part(None, Vec3::new(0.11, 0.5, 0.0), &|m| m.block(Vec3::new(0.0, -0.25, 0.0), Vec3::new(0.15, 0.5, 0.17), pal::METAL)),
        part(None, Vec3::new(-0.11, 0.5, 0.0), &|m| m.block(Vec3::new(0.0, -0.25, 0.0), Vec3::new(0.15, 0.5, 0.17), pal::METAL)),
        part(Some(TORSO), Vec3::new(0.29, 0.4, 0.0), &|m| {
            m.block(Vec3::new(0.0, -0.18, 0.0), Vec3::new(0.12, 0.36, 0.12), pal::PLAYER_BODY);
        }),
        part(Some(TORSO), Vec3::new(-0.29, 0.4, 0.0), &|m| {
            m.block(Vec3::new(0.0, -0.18, 0.0), Vec3::new(0.12, 0.36, 0.12), pal::PLAYER_BODY);
            m.block(Vec3::new(0.0, -0.42, 0.04), Vec3::new(0.14, 0.26, 0.16), pal::METAL); // blaster
            m.cylinder(Vec3::new(0.0, -0.66, 0.04), 0.04, 0.1, 6, pal::PLAYER_SHOT);
        }),
    ];

    let charger = vec![
        part(None, Vec3::new(0.0, 0.45, 0.0), &|m| {
            m.block(Vec3::new(0.0, 0.25, 0.0), Vec3::new(0.7, 0.5, 0.5), pal::CHARGER);
            m.block(Vec3::new(0.0, 0.55, -0.05), Vec3::new(0.5, 0.15, 0.4), pal::CHARGER);
        }),
        part(Some(TORSO), Vec3::new(0.0, 0.35, 0.25), &|m| {
            m.block(Vec3::new(0.0, 0.0, 0.08), Vec3::new(0.36, 0.26, 0.2), pal::CHARGER);
            m.block(Vec3::new(0.0, 0.04, 0.19), Vec3::new(0.24, 0.06, 0.04), pal::EYE);
        }),
        part(None, Vec3::new(0.18, 0.45, 0.0), &|m| m.block(Vec3::new(0.0, -0.22, 0.0), Vec3::new(0.18, 0.45, 0.2), pal::METAL)),
        part(None, Vec3::new(-0.18, 0.45, 0.0), &|m| m.block(Vec3::new(0.0, -0.22, 0.0), Vec3::new(0.18, 0.45, 0.2), pal::METAL)),
        part(Some(TORSO), Vec3::new(0.43, 0.42, 0.0), &|m| m.block(Vec3::new(0.0, -0.25, 0.05), Vec3::new(0.18, 0.5, 0.2), pal::CHARGER)),
        part(Some(TORSO), Vec3::new(-0.43, 0.42, 0.0), &|m| m.block(Vec3::new(0.0, -0.25, 0.05), Vec3::new(0.18, 0.5, 0.2), pal::CHARGER)),
    ];

    let drone = vec![
        part(None, Vec3::new(0.0, DRONE_HOVER, 0.0), &|m| {
            m.sphere(Vec3::ZERO, 0.3, 4, 8, pal::DRONE);
            m.block(Vec3::new(0.0, 0.0, 0.26), Vec3::new(0.2, 0.1, 0.1), pal::EYE);
            m.block(Vec3::new(0.0, -0.3, 0.1), Vec3::new(0.08, 0.12, 0.2), pal::METAL); // gun
        }),
        part(Some(TORSO), Vec3::new(0.38, 0.0, 0.0), &|m| m.cylinder(Vec3::new(0.0, -0.06, 0.0), 0.14, 0.12, 6, pal::METAL)),
        part(Some(TORSO), Vec3::new(-0.38, 0.0, 0.0), &|m| m.cylinder(Vec3::new(0.0, -0.06, 0.0), 0.14, 0.12, 6, pal::METAL)),
    ];

    Models {
        floors_cut,
        floors_full,
        crates,
        player,
        charger,
        drone,
        player_shot: store.build(|m| m.sphere(Vec3::ZERO, PROJECTILE_RADIUS, 3, 6, pal::PLAYER_SHOT)),
        enemy_shot: store.build(|m| m.sphere(Vec3::ZERO, ENEMY_SHOT_RADIUS, 3, 6, pal::ENEMY_SHOT)),
        bolt: store.build(|m| m.cylinder(Vec3::new(0.0, -0.05, 0.0), 0.14, 0.1, 6, pal::BOLT)),
        ammo: [pal::PLAYER_SHOT, pal::BOMB].map(|c| store.build(|m| m.block(Vec3::ZERO, Vec3::new(0.3, 0.22, 0.22), c))),
        bomb: store.build(|m| m.sphere(Vec3::ZERO, BOMB_RADIUS, 3, 6, pal::BOMB)),
        explosion: store.build(|m| m.sphere(Vec3::ZERO, 1.0, 4, 8, pal::EXPLOSION)),
        shadow: store.build(|m| m.disc(1.0, 10, pal::SHADOW)),
        bars: [pal::MOVE_MARK, pal::MOVE_MARK_FULL, pal::AIM_LINE, pal::AIM_LINE_FIRE].map(|c| {
            store.build(|m| {
                let v = |x, z| Vec3::new(x, 0.0, z);
                m.quad([v(-0.5, 0.0), v(0.5, 0.0), v(0.5, 1.0), v(-0.5, 1.0)], Vec3::Y, Look(c, Pattern::Flat))
            })
        }),
        debris: store.build(|m| m.block(Vec3::ZERO, Vec3::splat(DEBRIS_SIZE), pal::WOOD)),
        shuttle: store.build(shuttle_hull),
        ramp: store.build(shuttle_ramp),
    }
}

const TRIM: Look = Look(pal::WALL_TRIM, Pattern::Metal);
const PANEL: Look = Look(pal::WALL, Pattern::Panel);
const PLATE: Look = Look(pal::WALL_PLATE, Pattern::Metal);
const RIB: Look = Look(pal::METAL, Pattern::Metal);
const PIPE: Look = Look(pal::PIPE, Pattern::Metal);
const GLASS: Look = Look(pal::SPACE, Pattern::Space);

/// Wall styles for the bays between ribs.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Bay {
    Panel,
    Plated,
    Vent,
    Pipes,
    Window,
}
/// Cross-section points and one look per segment.
type Section = (Vec<(f32, f32)>, Vec<Look>);

const BAYS: [Bay; 4] = [Bay::Panel, Bay::Plated, Bay::Vent, Bay::Pipes];

/// A bay's cross-section (out, y) up to WALL_HEIGHT, floor level at y = 0,
/// with one look per segment. Every bay stays within WALL_RIB_OUT.
fn bay_section(bay: Bay) -> Section {
    let s = SLAB_THICKNESS;
    let h = WALL_HEIGHT;
    let skirting = vec![(0.0, -s), (0.0, 0.0), (0.05, 0.0), (0.05, 0.16)];
    let (mut pts, mut looks) = (skirting, vec![TRIM, TRIM, TRIM]);
    let mut add = |p: &[(f32, f32)], l: Look| {
        for &q in p {
            pts.push(q);
            looks.push(l);
        }
    };
    match bay {
        Bay::Panel => {
            add(&[(-0.03, 0.16), (-0.03, 1.22)], PANEL);
            add(&[(0.04, 1.3), (0.04, h)], TRIM);
        }
        Bay::Plated => {
            // overlapping plates, each leaning back from a lip at its bottom
            add(&[(0.0, 0.16), (0.05, 0.16), (0.0, 0.6), (0.05, 0.6), (0.0, 1.05), (0.05, 1.05), (0.0, h)], PLATE);
        }
        Bay::Vent => {
            add(&[(-0.05, 0.16), (-0.05, 0.4)], PANEL);
            for k in 0..5 {
                let y = 0.4 + k as f32 * 0.14;
                add(&[(0.02, y + 0.14), (-0.05, y + 0.14)], RIB); // louvre face, then its top
            }
            add(&[(-0.05, 1.22)], PANEL);
            add(&[(0.04, 1.3), (0.04, h)], TRIM);
        }
        Bay::Pipes => {
            add(&[(-0.03, 0.16), (-0.03, 0.8)], PANEL);
            for c in [0.9, 1.12] {
                // half a pipe, bottom to top, standing out from the panel
                let r = 0.08;
                add(&(0..=6).map(|k| {
                    let a = (k as f32 / 6.0 - 0.5) * std::f32::consts::PI;
                    (-0.03 + r * a.cos(), c + r * a.sin())
                }).collect::<Vec<_>>(), PIPE);
            }
            add(&[(-0.03, 1.22)], PANEL);
            add(&[(0.04, 1.3), (0.04, h)], TRIM);
        }
        Bay::Window => {
            add(&[(0.06, 0.34), (0.06, 0.4), (-0.08, 0.4)], TRIM); // sill
            add(&[(-0.08, 1.2)], GLASS);
            add(&[(0.04, 1.2), (0.04, h)], TRIM); // lintel
        }
    }
    (pts, looks)
}

/// Extend a cross-section that ends at WALL_HEIGHT up to `top`, then back
/// to the contour so the wall-top quads close it.
fn to_top(mut pts: Vec<(f32, f32)>, mut looks: Vec<Look>, top: f32) -> Section {
    let (o, _) = *pts.last().unwrap();
    let l = *looks.last().unwrap();
    pts.extend([(o, top), (0.0, top)]);
    looks.extend([l, TRIM]);
    (pts, looks)
}

/// Closed outlines of the wall region (counter-clockwise, outside on the
/// right), with every tile edge split into WALL_SUBDIV pieces.
fn wall_loops(level: &Level, f: usize) -> Vec<Vec<Vec2>> {
    let wall = |x, z| level.tile(f, x, z) == Tile::Wall;
    let mut next: HashMap<IVec2, Vec<IVec2>> = HashMap::new();
    for (z, row) in level.floors[f].iter().enumerate() {
        for x in 0..row.len() {
            let (x, z) = (x as i32, z as i32);
            if !wall(x, z) {
                continue;
            }
            let c = |dx, dz| IVec2::new(x + dx, z + dz);
            for (open, a, b) in [
                (!wall(x, z - 1), c(0, 0), c(1, 0)),
                (!wall(x + 1, z), c(1, 0), c(1, 1)),
                (!wall(x, z + 1), c(1, 1), c(0, 1)),
                (!wall(x - 1, z), c(0, 1), c(0, 0)),
            ] {
                if open {
                    next.entry(a).or_default().push(b);
                }
            }
        }
    }
    let mut loops = vec![];
    while let Some(&start) = next.iter().find(|(_, v)| !v.is_empty()).map(|(k, _)| k) {
        let mut corners = vec![start];
        let mut at = next.get_mut(&start).unwrap().pop().unwrap();
        while at != start {
            corners.push(at);
            at = next.get_mut(&at).and_then(|v| v.pop()).unwrap_or(start);
        }
        loops.push(
            (0..corners.len())
                .flat_map(|i| {
                    let (a, b) = (corners[i].as_vec2(), corners[(i + 1) % corners.len()].as_vec2());
                    (0..WALL_SUBDIV).map(move |k| a.lerp(b, k as f32 / WALL_SUBDIV as f32))
                })
                .collect(),
        );
    }
    loops
}

/// Sweep the walls of one floor. Ribs stand at every corner and every
/// WALL_RIB_SPACING along straight runs; each bay between two ribs takes a
/// style from a hash of where it starts. A bay facing into the station with
/// space directly behind it may become a window.
fn walls(m: &mut MeshData, level: &Level, f: usize, top: f32) {
    let rib = to_top(vec![(WALL_RIB_OUT, -SLAB_THICKNESS), (WALL_RIB_OUT, WALL_HEIGHT)], vec![RIB], top);
    let rib = Profile { pts: &rib.0, looks: &rib.1 };
    let styles: Vec<(Bay, Section)> = BAYS
        .iter()
        .chain([&Bay::Window])
        .map(|&b| {
            let (p, l) = bay_section(b);
            (b, to_top(p, l, top))
        })
        .collect();
    let bay_profiles: Vec<(Bay, Profile)> = styles.iter().map(|(b, (p, l))| (*b, Profile { pts: p, looks: l })).collect();
    let profile_of = |b: Bay| &bay_profiles.iter().find(|(x, _)| *x == b).unwrap().1;

    let walkable = |p: Vec2| matches!(level.tile_at(f, p), Tile::Floor | Tile::Grate);
    for contour in wall_loops(level, f) {
        let n = contour.len();
        let dir = |i: usize| (contour[(i + 1) % n] - contour[i]).normalize();
        let out = |i: usize| Vec2::new(dir(i).y, -dir(i).x);
        let turns = |i: usize| dir((i + n - 1) % n).dot(dir(i)) < 0.99;
        let mid = |i: usize| (contour[i] + contour[(i + 1) % n]) / 2.0;
        let is_rib = |i: usize| {
            let along = if dir(i).x.abs() > 0.5 { mid(i).x } else { mid(i).y };
            turns(i) || turns((i + 1) % n) || along.rem_euclid(WALL_RIB_SPACING) < 1.0 / WALL_SUBDIV as f32
        };
        // window-capable: floor in front, a one-tile wall, then void
        let looks_out = |i: usize| walkable(mid(i) + out(i) * 0.5) && level.tile_at(f, mid(i) - out(i) * 1.5) == Tile::Void;
        // walk each bay (run between ribs), starting just after some rib
        let Some(first) = (0..n).find(|&i| is_rib(i)) else { continue };
        let mut style: Vec<Option<Bay>> = vec![None; n];
        let mut i = (first + 1) % n;
        while i != first {
            if is_rib(i) {
                i = (i + 1) % n;
                continue;
            }
            let run: Vec<usize> = std::iter::successors(Some(i), |&k| Some((k + 1) % n)).take_while(|&k| !is_rib(k)).collect();
            let start = contour[run[0]];
            let (sx, sz) = (start.x.round() as i32, start.y.round() as i32);
            let window = run.iter().all(|&k| looks_out(k)) && props::hash(f, sx, sz, 80) < WINDOW_CHANCE;
            let bay = if window { Bay::Window } else { BAYS[(props::hash(f, sx, sz, 81) * BAYS.len() as f32) as usize % BAYS.len()] };
            for &k in &run {
                style[k] = Some(bay);
            }
            i = (run[run.len() - 1] + 1) % n;
        }
        // keep only the points where the direction or the profile changes
        let keep: Vec<usize> = (0..n).filter(|&i| turns(i) || style[i] != style[(i + n - 1) % n]).collect();
        let points: Vec<Vec2> = keep.iter().map(|&i| contour[i]).collect();
        let profiles: Vec<&Profile> = keep.iter().map(|&i| style[i].map_or(&rib, |b| profile_of(b))).collect();
        m.loft(&points, floor_y(f), 1.0, |i| profiles[i]);
    }
}

/// Static geometry for one floor, in world space, walls ending at `top`.
fn floor_mesh(level: &Level, f: usize, top: f32) -> MeshData {
    let mut m = MeshData::default();
    let y = floor_y(f);
    for (z, row) in level.floors[f].iter().enumerate() {
        for (x, &t) in row.iter().enumerate() {
            let (xi, zi) = (x as i32, z as i32);
            let x0 = Vec3::new(x as f32, y, z as f32);
            match t {
                Tile::Floor => {
                    let n = |dx, dz| matches!(level.tile(f, xi + dx, zi + dz), Tile::Floor | Tile::Wall);
                    let faces = [!n(-1, 0), !n(1, 0), false, false, !n(0, -1), !n(0, 1)];
                    m.cuboid_faces(x0 - Vec3::Y * SLAB_THICKNESS, x0 + Vec3::new(1.0, 0.0, 1.0), TRIM, faces);
                    let top = [x0, x0 + Vec3::Z, x0 + Vec3::new(1.0, 0.0, 1.0), x0 + Vec3::X];
                    m.quad(top, Vec3::Y, Look(pal::FLOOR, Pattern::Deck));
                }
                Tile::Wall => {
                    let h = x0 + Vec3::Y * top;
                    m.quad([h, h + Vec3::Z, h + Vec3::new(1.0, 0.0, 1.0), h + Vec3::X], Vec3::Y, TRIM);
                }
                Tile::Grate => {
                    for k in 0..3 {
                        let z0 = z as f32 + k as f32 / 3.0 + 0.08;
                        let bar = Look(pal::GRATE, Pattern::Metal);
                        m.cuboid(Vec3::new(x as f32, y - 0.1, z0), Vec3::new(x as f32 + 1.0, y, z0 + 0.18), bar);
                    }
                }
                Tile::Void => {}
            }
        }
    }
    walls(&mut m, level, f, top);
    let pad = |m: &mut MeshData, s: &crate::level::Spot, c| {
        m.block(Vec3::new(s.x, y + 0.04, s.z), Vec3::new(0.9, 0.08, 0.9), c)
    };
    for (a, b) in &level.file.elevators {
        for s in [a, b].into_iter().filter(|s| s.floor == f) {
            pad(&mut m, s, pal::ELEVATOR);
        }
    }
    for s in level.file.checkpoints.iter().filter(|s| s.floor == f) {
        pad(&mut m, s, pal::CHECKPOINT);
    }

    for p in level.props.iter().filter(|p| p.floor == f && !p.breakable()) {
        props::build(&mut m, p, y);
    }
    m
}

const HULL: Look = Look(pal::SHUTTLE_HULL, Pattern::Paint);
const STRIPE: Look = Look(pal::SHUTTLE_STRIPE, Pattern::Paint);
const CANOPY: Look = Look(pal::SHUTTLE_GLASS, Pattern::Flat);
const UNDERSIDE: Look = Look(pal::WALL_TRIM, Pattern::Metal);

/// Shuttle hull, swept round its outline: skids set in under the belly,
/// sides bulging out to an orange stripe, a window band, then a sloped roof.
static HULL_PROFILE: Profile = Profile {
    pts: &[(-0.35, 0.0), (-0.35, 0.2), (-0.05, 0.3), (0.0, 0.55), (0.0, 0.68), (0.0, 0.8), (-0.08, 0.92), (-0.2, 1.06), (-0.45, 1.22)],
    looks: &[UNDERSIDE, UNDERSIDE, HULL, HULL, STRIPE, HULL, CANOPY, HULL],
};

/// Where the ramp hinges, relative to the shuttle's centre at floor level.
pub const RAMP_HINGE: Vec3 = Vec3::new(0.0, 0.3, SHUTTLE_L as f32 / 2.0 - 0.12);

/// The shuttle around its centre at floor level: a hull whose outline is
/// round at the nose (-z) and square at the tail, a fin, two engines and an
/// open hatch at the back.
fn shuttle_hull(m: &mut MeshData) {
    let (y, cx) = (0.0, 0.0);
    let half = SHUTTLE_W as f32 / 2.0 - 0.2;
    let tail = SHUTTLE_L as f32 / 2.0 - 0.15;
    let nose = -SHUTTLE_L as f32 / 2.0 + 0.15 + half; // centre of the round nose
    // counter-clockwise like the props: along the nose from -x to +x, then back
    let mut outline: Vec<Vec2> = (0..=8)
        .map(|k| {
            let a = std::f32::consts::PI * (1.0 + k as f32 / 8.0);
            Vec2::new(cx + half * a.cos(), nose + half * a.sin())
        })
        .collect();
    outline.extend([Vec2::new(cx + half, tail), Vec2::new(cx - half, tail)]);
    m.loft(&outline, y, 1.0, |_| &HULL_PROFILE);
    let (out, top) = *HULL_PROFILE.pts.last().unwrap();
    m.cap(&outline, y + top, out, HULL);
    m.block(Vec3::new(cx, y + top + 0.25, tail - 0.5), Vec3::new(0.1, 0.5, 0.8), pal::SHUTTLE_STRIPE); // fin
    for side in [-1.0, 1.0] {
        m.block(Vec3::new(cx + side * 0.65, y + 0.55, tail + 0.08), Vec3::new(0.45, 0.35, 0.16), pal::WALL_TRIM); // engine
    }
    m.block(Vec3::new(cx, y + 0.55, tail + 0.01), Vec3::new(0.7, 0.5, 0.02), pal::SHUTTLE_GLASS); // open hatch
}

/// The ramp, hinged at the origin and reaching out along +z; it closes over
/// the hatch when turned up.
fn shuttle_ramp(m: &mut MeshData) {
    m.cuboid(Vec3::new(-0.35, -0.02, 0.0), Vec3::new(0.35, 0.02, 0.62), HULL);
}

/// Pose state for a character, sampled at the stepped animation time.
pub struct PoseInput {
    pub t: f32,
    pub moving: bool,
    pub windup: Option<f32>, // charger windup progress 0..1
    pub lunge: bool,
    pub dash: bool,
}

/// Local pose rotation for each part.
pub fn pose(rig_len: usize, is_drone: bool, p: &PoseInput) -> Vec<Mat4> {
    let mut out = vec![Mat4::IDENTITY; rig_len];
    if is_drone {
        out[TORSO] = Mat4::from_translation(Vec3::Y * (p.t * 4.0).sin() * 0.08);
        return out;
    }
    let walk = if p.moving { (p.t * 12.0).sin() * 0.6 } else { 0.0 };
    out[LEG_L] = Mat4::from_rotation_x(walk);
    out[LEG_R] = Mat4::from_rotation_x(-walk);
    out[ARM_L] = Mat4::from_rotation_x(-walk * 0.6);
    out[ARM_R] = Mat4::from_rotation_x(walk * 0.6);
    if p.dash {
        out[TORSO] = Mat4::from_rotation_x(0.5);
    }
    if let Some(s) = p.windup {
        out[TORSO] = Mat4::from_rotation_x(-0.4 * s);
        out[ARM_L] = Mat4::from_rotation_x(-2.6 * s);
        out[ARM_R] = Mat4::from_rotation_x(-2.6 * s);
    }
    if p.lunge {
        out[TORSO] = Mat4::from_rotation_x(0.5);
        out[ARM_L] = Mat4::from_rotation_x(-FRAC_PI_2);
        out[ARM_R] = Mat4::from_rotation_x(-FRAC_PI_2);
    }
    out
}

/// Player arms: the right holds the blaster forward.
pub fn player_arms(out: &mut [Mat4]) {
    out[ARM_R] = Mat4::from_rotation_x(-FRAC_PI_2);
}

/// World matrices for each part given the root transform and pose.
pub fn rig_world(rig: &Rig, root: Mat4, pose: &[Mat4]) -> Vec<Mat4> {
    let mut world: Vec<Mat4> = Vec::with_capacity(rig.len());
    for (i, part) in rig.iter().enumerate() {
        let parent = part.parent.map_or(root, |p| world[p]);
        world.push(parent * Mat4::from_translation(part.offset) * pose[i]);
    }
    world
}
