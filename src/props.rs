//! Environmental props (crate stacks, barrels): where they go and their
//! geometry. Placement is a seeded rule over the tile grid, not hand-placed.

use crate::level::{Level, Tile};
use crate::mesh::{Look, MeshData, Pattern, Profile};
use crate::palette as pal;
use crate::tuning::*;
use glam::Vec2;

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Crates(u32),  // stack height
    Barrels(u32), // how many share the tile
}

#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub floor: usize,
    pub x: i32,
    pub z: i32,
    pub kind: Kind,
}

/// Deterministic hash of a tile and a salt, in [0, 1).
pub fn hash(f: usize, x: i32, z: i32, salt: u32) -> f32 {
    let mut h = (f as u32).wrapping_mul(0x9E37_79B9) ^ (x as u32).wrapping_mul(0x85EB_CA6B) ^ (z as u32).wrapping_mul(0xC2B2_AE35) ^ salt.wrapping_mul(0x27D4_EB2F);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1 << 24) as f32
}

const ORTHO: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Props go against walls, more often in corners, taller where more wall
/// surrounds them. A prop is skipped if it would cut any walkable area in
/// two, or if it sits near something the player must reach.
pub fn place(level: &Level) -> Vec<Prop> {
    let file = &level.file;
    let mut keep_out: Vec<(usize, Vec2)> = vec![(file.player_start.floor, Vec2::new(file.player_start.x, file.player_start.z))];
    keep_out.extend(file.checkpoints.iter().map(|s| (s.floor, Vec2::new(s.x, s.z))));
    keep_out.extend(file.elevators.iter().flat_map(|(a, b)| [a, b]).map(|s| (s.floor, Vec2::new(s.x, s.z))));
    for a in &file.arenas {
        keep_out.extend(a.doors.iter().map(|&(x, z)| (a.floor, Vec2::new(x as f32 + 0.5, z as f32 + 0.5))));
        keep_out.extend(a.waves.iter().flatten().map(|s| (a.floor, Vec2::new(s.x, s.z))));
    }

    let mut props = vec![];
    for f in 0..level.floors.len() {
        let mut blocked = std::collections::HashSet::new();
        let pieces = |blocked: &std::collections::HashSet<(i32, i32)>| walkable_pieces(level, f, blocked);
        let before = pieces(&blocked);
        for (z, row) in level.floors[f].iter().enumerate() {
            for x in 0..row.len() {
                let (x, z) = (x as i32, z as i32);
                let t = |dx, dz| level.tile(f, x + dx, z + dz);
                if t(0, 0) != Tile::Floor {
                    continue;
                }
                let walls: Vec<bool> = ORTHO.iter().map(|&(dx, dz)| t(dx, dz) == Tile::Wall).collect();
                let n_walls = walls.iter().filter(|&&w| w).count();
                let corner = (walls[0] || walls[1]) && (walls[2] || walls[3]);
                let around = (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| (dx, dz)));
                let near_edge = around.clone().any(|(dx, dz)| matches!(t(dx, dz), Tile::Void | Tile::Grate));
                let landing = f + 1 < level.floors.len() && level.tile(f + 1, x, z) == Tile::Void
                    && around.clone().any(|(dx, dz)| matches!(level.tile(f + 1, x + dx, z + dz), Tile::Floor | Tile::Grate));
                let centre = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
                let kept = keep_out.iter().any(|&(kf, p)| kf == f && p.distance(centre) < PROP_KEEP_OUT);
                let chance = if corner { PROP_CORNER_CHANCE } else { PROP_WALL_CHANCE };
                if n_walls == 0 || near_edge || landing || kept || hash(f, x, z, 1) >= chance {
                    continue;
                }
                blocked.insert((x, z));
                if pieces(&blocked) != before {
                    blocked.remove(&(x, z));
                    continue;
                }
                let walls8 = around.filter(|&(dx, dz)| t(dx, dz) == Tile::Wall).count() as f32;
                let kind = if hash(f, x, z, 2) < PROP_BARREL_SHARE {
                    Kind::Barrels(2 + (hash(f, x, z, 3) * 2.0) as u32)
                } else {
                    Kind::Crates(1 + (hash(f, x, z, 3) * walls8 / 2.0).min(CRATE_MAX_STACK as f32 - 1.0) as u32)
                };
                props.push(Prop { floor: f, x, z, kind });
            }
        }
    }
    props
}

/// Number of separate walkable areas on a floor.
fn walkable_pieces(level: &Level, f: usize, blocked: &std::collections::HashSet<(i32, i32)>) -> usize {
    let open = |x: i32, z: i32| matches!(level.tile(f, x, z), Tile::Floor | Tile::Grate) && !blocked.contains(&(x, z));
    let mut seen = std::collections::HashSet::new();
    let mut pieces = 0;
    for (z, row) in level.floors[f].iter().enumerate() {
        for x in 0..row.len() {
            let start = (x as i32, z as i32);
            if !open(start.0, start.1) || !seen.insert(start) {
                continue;
            }
            pieces += 1;
            let mut stack = vec![start];
            while let Some((x, z)) = stack.pop() {
                for (dx, dz) in ORTHO {
                    let n = (x + dx, z + dz);
                    if open(n.0, n.1) && seen.insert(n) {
                        stack.push(n);
                    }
                }
            }
        }
    }
    pieces
}

const WOOD: Look = Look(pal::WOOD, Pattern::Wood);
const WOOD_DARK: Look = Look(pal::WOOD_DARK, Pattern::Wood);
const HOOP: Look = Look(pal::METAL, Pattern::Metal);

/// Crate sides, y as a fraction of the crate's height: a frame band at the
/// top and bottom with recessed planks between.
static CRATE_SIDE: Profile = Profile {
    pts: &[(0.0, 0.0), (0.0, 0.14), (-0.04, 0.14), (-0.04, 0.86), (0.0, 0.86), (0.0, 1.0)],
    looks: &[WOOD_DARK, WOOD_DARK, WOOD, WOOD_DARK, WOOD_DARK],
};
/// Corner boards: flush frame all the way up.
static CRATE_CORNER: Profile = Profile {
    pts: &[(0.0, 0.0), (0.0, 0.14), (0.0, 0.14), (0.0, 0.86), (0.0, 0.86), (0.0, 1.0)],
    looks: &[WOOD_DARK, WOOD_DARK, WOOD_DARK, WOOD_DARK, WOOD_DARK],
};

/// Barrel, y in world units: two hoops and a lid recessed inside the rim.
/// Segments marked BODY take the barrel's paint.
const BODY: Look = Look([0.0; 3], Pattern::Paint);
static BARREL: Profile = Profile {
    pts: &[
        (0.0, 0.0), (0.0, 0.1), (0.02, 0.1), (0.02, 0.17), (0.0, 0.17), (0.0, 0.66),
        (0.02, 0.66), (0.02, 0.73), (0.0, 0.73), (0.0, 0.84), (-0.03, 0.84), (-0.03, 0.8),
    ],
    looks: &[BODY, HOOP, HOOP, HOOP, BODY, HOOP, HOOP, HOOP, BODY, HOOP, HOOP],
};

fn square(c: Vec2, half: f32, yaw: f32) -> Vec<Vec2> {
    // counter-clockwise in the (x, z) plane, so the outside is on the right
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .iter()
        .map(|&(a, b)| c + Vec2::from_angle(yaw).rotate(Vec2::new(a, b) * half))
        .collect()
}

fn subdivide(contour: &[Vec2], parts: usize) -> Vec<Vec2> {
    (0..contour.len())
        .flat_map(|i| {
            let (a, b) = (contour[i], contour[(i + 1) % contour.len()]);
            (0..parts).map(move |k| a.lerp(b, k as f32 / parts as f32))
        })
        .collect()
}

pub fn build(m: &mut MeshData, p: &Prop, floor_y: f32) {
    let (f, x, z) = (p.floor, p.x, p.z);
    let centre = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
    match p.kind {
        Kind::Crates(n) => {
            let mut y = floor_y;
            for i in 0..n {
                let s = CRATE_SIZE * (1.0 - CRATE_SHRINK * i as f32);
                let yaw = (hash(f, x, z, 10 + i) - 0.5) * CRATE_YAW_JITTER;
                let slack = ((1.0 - s) / 2.0 - 0.03).max(0.0);
                let off = Vec2::new(hash(f, x, z, 20 + i) - 0.5, hash(f, x, z, 30 + i) - 0.5) * 2.0 * slack;
                let c = subdivide(&square(centre + off, s / 2.0, yaw), CRATE_BOARDS);
                // the first and last board along each side are corner boards
                let corner = |e: usize| e.is_multiple_of(CRATE_BOARDS) || e % CRATE_BOARDS == CRATE_BOARDS - 1;
                m.loft(&c, y, s, |e| if corner(e) { &CRATE_CORNER } else { &CRATE_SIDE });
                m.cap(&c, y + s, 0.0, WOOD);
                y += s;
            }
        }
        Kind::Barrels(n) => {
            let turn = hash(f, x, z, 40) * std::f32::consts::TAU;
            for i in 0..n {
                let a = turn + i as f32 / n as f32 * std::f32::consts::TAU;
                let c = centre + Vec2::from_angle(a) * BARREL_SPREAD;
                let paint = Look(if hash(f, x, z, 50 + i) < 0.5 { pal::BARREL_A } else { pal::BARREL_B }, Pattern::Paint);
                let looks: Vec<Look> = BARREL.looks.iter().map(|&l| if l.1 == Pattern::Paint { paint } else { l }).collect();
                let barrel = Profile { pts: BARREL.pts, looks: &looks };
                // counter-clockwise ring
                let ring: Vec<Vec2> = (0..BARREL_SIDES)
                    .map(|k| c + Vec2::from_angle(k as f32 / BARREL_SIDES as f32 * std::f32::consts::TAU) * BARREL_RADIUS)
                    .collect();
                m.loft(&ring, floor_y, 1.0, |_| &barrel);
                let (out, top) = *BARREL.pts.last().unwrap();
                m.cap(&ring, floor_y + top, out, paint);
            }
        }
    }
}
