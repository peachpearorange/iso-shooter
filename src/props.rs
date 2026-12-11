//! Environmental props (crate stacks, barrels, lockers, planters...): where
//! they go and their geometry. Placement is a seeded rule over the tile grid,
//! weighted by the theme of the room a tile is in, not hand-placed.

use crate::level::{Level, Tile};
use crate::mesh::{Look, MeshData, Pattern, Profile};
use crate::palette as pal;
use crate::tuning::*;
use glam::Vec2;

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Crates(u32),  // stack height; breakable
    Barrels(u32), // how many share the tile
    Tank,
    Terminal,
    Machine,
    Locker,
    Planter,
}

#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub floor: usize,
    pub x: i32,
    pub z: i32,
    pub kind: Kind,
}

impl Prop {
    pub fn breakable(&self) -> bool {
        matches!(self.kind, Kind::Crates(_))
    }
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
/// two, or if it sits near a spawn or pad.
pub fn place(level: &Level) -> Vec<Prop> {
    let file = &level.file;
    let mut keep_out: Vec<(usize, Vec2)> = vec![(file.player_start.floor, Vec2::new(file.player_start.x, file.player_start.z))];
    keep_out.extend(file.checkpoints.iter().map(|s| (s.floor, Vec2::new(s.x, s.z))));
    keep_out.extend(file.elevators.iter().flat_map(|(a, b)| [a, b]).map(|s| (s.floor, Vec2::new(s.x, s.z))));
    keep_out.extend(file.enemies.iter().map(|s| (s.floor, Vec2::new(s.x, s.z))));
    if let Some(s) = file.shuttle {
        keep_out.extend([s.entry(), s.door(), s.outside()].iter().map(|d| (d.floor, Vec2::new(d.x, d.z))));
    }

    let mut props = vec![];
    for f in 0..level.floors.len() {
        // the shuttle blocks walking, so props mustn't seal it off either
        let mut blocked: std::collections::HashSet<(i32, i32)> = level.floors[f]
            .iter()
            .enumerate()
            .flat_map(|(z, row)| (0..row.len()).map(move |x| (x as i32, z as i32)))
            .filter(|&(x, z)| file.shuttle.is_some_and(|s| s.covers(f, x, z)))
            .collect();
        let pieces = |blocked: &std::collections::HashSet<(i32, i32)>| walkable_pieces(level, f, blocked);
        let before = pieces(&blocked);
        for (z, row) in level.floors[f].iter().enumerate() {
            for x in 0..row.len() {
                let (x, z) = (x as i32, z as i32);
                let t = |dx, dz| level.tile(f, x + dx, z + dz);
                if t(0, 0) != Tile::Floor || blocked.contains(&(x, z)) {
                    continue;
                }
                let (density, interior, weights) = match level.room_at(f, x, z) {
                    Some(r) => THEME_PROPS[r.theme as usize],
                    None => (1.0, 0.0, PROP_WEIGHTS),
                };
                let walls: Vec<bool> = ORTHO.iter().map(|&(dx, dz)| t(dx, dz) == Tile::Wall).collect();
                let n_walls = walls.iter().filter(|&&w| w).count();
                let corner = (walls[0] || walls[1]) && (walls[2] || walls[3]);
                let around = (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| (dx, dz)));
                let near_edge = around.clone().any(|(dx, dz)| matches!(t(dx, dz), Tile::Void | Tile::Grate));
                let landing = f + 1 < level.floors.len() && level.tile(f + 1, x, z) == Tile::Void
                    && around.clone().any(|(dx, dz)| matches!(level.tile(f + 1, x + dx, z + dz), Tile::Floor | Tile::Grate));
                let centre = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
                let kept = keep_out.iter().any(|&(kf, p)| kf == f && p.distance(centre) < PROP_KEEP_OUT);
                let chance = match n_walls {
                    0 => interior,
                    _ if corner => PROP_CORNER_CHANCE * density,
                    _ => PROP_WALL_CHANCE * density,
                };
                if near_edge || landing || kept || hash(f, x, z, 1) >= chance {
                    continue;
                }
                blocked.insert((x, z));
                if pieces(&blocked) != before {
                    blocked.remove(&(x, z));
                    continue;
                }
                let walls8 = around.filter(|&(dx, dz)| t(dx, dz) == Tile::Wall).count() as f32;
                // pick a kind by its weight
                let total: f32 = weights.iter().sum();
                let mut roll = hash(f, x, z, 2) * total;
                let pick = weights.iter().position(|&w| { roll -= w; roll < 0.0 }).unwrap_or(0);
                let kind = match pick {
                    0 => Kind::Crates(1 + (hash(f, x, z, 3) * walls8 / 2.0).min(CRATE_MAX_STACK as f32 - 1.0) as u32),
                    1 => Kind::Barrels(2 + (hash(f, x, z, 3) * 2.0) as u32),
                    2 => Kind::Tank,
                    3 => Kind::Terminal,
                    4 => Kind::Machine,
                    5 => Kind::Locker,
                    _ => Kind::Planter,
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
const STEEL: Look = Look(pal::METAL, Pattern::Metal);
const DARK_STEEL: Look = Look(pal::WALL_TRIM, Pattern::Metal);
const TANK_PAINT: Look = Look(pal::TANK, Pattern::Paint);
const MACHINE_PAINT: Look = Look(pal::MACHINE, Pattern::Paint);
const SCREEN: Look = Look(pal::SCREEN, Pattern::Screen);
const LOCKER_PAINT: Look = Look(pal::LOCKER, Pattern::Paint);
const SOIL: Look = Look(pal::SOIL, Pattern::Flat);

/// Crate sides, y as a fraction of the crate's height: a frame band at the
/// top and bottom with recessed planks between.
static CRATE_SIDE: Profile = Profile {
    pts: &[(0.0, 0.0), (0.0, 0.14), (-0.04, 0.14), (-0.04, 0.86), (0.0, 0.86), (0.0, 1.0)],
    looks: &[WOOD_DARK, WOOD_DARK, WOOD, WOOD_DARK, WOOD_DARK],
};
/// Corner boards: flush frame all the way up.
static CRATE_CORNER: Profile = Profile { pts: &[(0.0, 0.0), (0.0, 1.0)], looks: &[WOOD_DARK] };

/// Barrel, y in world units: two hoops and a lid recessed inside the rim.
/// Segments marked BODY take the barrel's paint.
const BODY: Look = Look([0.0; 3], Pattern::Paint);
static BARREL: Profile = Profile {
    pts: &[
        (0.0, 0.0), (0.0, 0.1), (0.02, 0.1), (0.02, 0.17), (0.0, 0.17), (0.0, 0.66),
        (0.02, 0.66), (0.02, 0.73), (0.0, 0.73), (0.0, 0.84), (-0.03, 0.84), (-0.03, 0.8),
    ],
    looks: &[BODY, STEEL, STEEL, STEEL, BODY, STEEL, STEEL, STEEL, BODY, STEEL, STEEL],
};

/// Gas tank, radius TANK_RADIUS: a foot ring, a tall body with one band,
/// and a dome closing towards the top valve.
static TANK: Profile = Profile {
    pts: &[
        (0.03, 0.0), (0.03, 0.08), (0.0, 0.08), (0.0, 0.7), (0.02, 0.7), (0.02, 0.78), (0.0, 0.78),
        (0.0, 1.1), (-0.03, 1.2), (-0.09, 1.28), (-0.17, 1.33), (-0.24, 1.35),
    ],
    looks: &[DARK_STEEL, DARK_STEEL, TANK_PAINT, STEEL, STEEL, STEEL, TANK_PAINT, TANK_PAINT, TANK_PAINT, TANK_PAINT, TANK_PAINT],
};

/// Terminal on a square plinth: narrow foot, flaring out to a desk edge,
/// with the screen set into the top.
static TERMINAL: Profile = Profile {
    pts: &[(-0.1, 0.0), (-0.1, 0.45), (0.04, 0.6), (0.04, 0.7), (-0.04, 0.7), (-0.04, 0.67)],
    looks: &[DARK_STEEL, STEEL, STEEL, STEEL, DARK_STEEL],
};

/// Machinery housing: plinth, louvred vents, top band.
static MACHINE_SIDE: Profile = Profile {
    pts: &[
        (0.0, 0.0), (0.0, 0.12), (-0.05, 0.12),
        (0.0, 0.2), (-0.05, 0.2), (0.0, 0.28), (-0.05, 0.28), (0.0, 0.36), (-0.05, 0.36), (0.0, 0.44),
        (-0.05, 0.44), (-0.05, 0.52), (0.0, 0.52), (0.0, 0.62),
    ],
    looks: &[
        DARK_STEEL, DARK_STEEL, STEEL, STEEL, STEEL, STEEL, STEEL, STEEL, STEEL, STEEL,
        DARK_STEEL, DARK_STEEL, MACHINE_PAINT,
    ],
};
/// Locker doors: a plinth, a plain door with vent slits near the top, and
/// a lip round the top; the door edges are the corner strips.
static LOCKER_SIDE: Profile = Profile {
    pts: &[
        (-0.03, 0.0), (-0.03, 0.06), (0.0, 0.06), (0.0, 0.9), (-0.03, 0.9), (0.0, 0.94), (-0.03, 0.94),
        (0.0, 0.98), (0.0, 1.12), (0.02, 1.12), (0.02, 1.18),
    ],
    looks: &[DARK_STEEL, DARK_STEEL, LOCKER_PAINT, DARK_STEEL, DARK_STEEL, DARK_STEEL, DARK_STEEL, LOCKER_PAINT, STEEL, STEEL],
};
static LOCKER_CORNER: Profile = Profile { pts: &[(-0.03, 0.0), (-0.03, 0.06), (0.0, 0.06), (0.0, 1.12), (0.02, 1.12), (0.02, 1.18)], looks: &[DARK_STEEL, DARK_STEEL, STEEL, STEEL, STEEL] };

/// Planter trough: a foot, sides, a rim; soil sits just under the rim.
static PLANTER: Profile = Profile {
    pts: &[(-0.04, 0.0), (-0.04, 0.05), (0.0, 0.05), (0.0, 0.32), (0.03, 0.32), (0.03, 0.36), (0.0, 0.36), (0.0, 0.33)],
    looks: &[DARK_STEEL, DARK_STEEL, STEEL, STEEL, STEEL, STEEL, STEEL],
};

static MACHINE_CORNER: Profile = Profile { pts: &[(0.0, 0.0), (0.0, 0.62)], looks: &[MACHINE_PAINT] };

fn square(c: Vec2, half: f32, yaw: f32) -> Vec<Vec2> {
    // counter-clockwise in the (x, z) plane, so the outside is on the right
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .iter()
        .map(|&(a, b)| c + Vec2::from_angle(yaw).rotate(Vec2::new(a, b) * half))
        .collect()
}

fn ring(c: Vec2, r: f32, sides: usize) -> Vec<Vec2> {
    (0..sides).map(|k| c + Vec2::from_angle(k as f32 / sides as f32 * std::f32::consts::TAU) * r).collect()
}

fn subdivide(contour: &[Vec2], parts: usize) -> Vec<Vec2> {
    (0..contour.len())
        .flat_map(|i| {
            let (a, b) = (contour[i], contour[(i + 1) % contour.len()]);
            (0..parts).map(move |k| a.lerp(b, k as f32 / parts as f32))
        })
        .collect()
}

/// A box swept from `side` with `corner` boards at both ends of every side.
fn boxed(m: &mut MeshData, c: &[Vec2], y: f32, s: f32, parts: usize, side: &Profile, corner: &Profile) {
    let edge = |e: usize| e.is_multiple_of(parts) || e % parts == parts - 1;
    m.loft(c, y, s, |e| if edge(e) { corner } else { side });
}

pub fn build(m: &mut MeshData, p: &Prop, floor_y: f32) {
    let (f, x, z) = (p.floor, p.x, p.z);
    let centre = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
    let twist = |salt| (hash(f, x, z, salt) - 0.5) * PROP_YAW_JITTER;
    match p.kind {
        Kind::Crates(n) => {
            let mut y = floor_y;
            for i in 0..n {
                let s = CRATE_SIZE * (1.0 - CRATE_SHRINK * i as f32);
                let slack = ((1.0 - s) / 2.0 - 0.03).max(0.0);
                let off = Vec2::new(hash(f, x, z, 20 + i) - 0.5, hash(f, x, z, 30 + i) - 0.5) * 2.0 * slack;
                let c = subdivide(&square(centre + off, s / 2.0, twist(10 + i)), CRATE_BOARDS);
                boxed(m, &c, y, s, CRATE_BOARDS, &CRATE_SIDE, &CRATE_CORNER);
                m.cap(&c, y + s, 0.0, WOOD);
                y += s;
            }
        }
        Kind::Barrels(n) => {
            let turn = hash(f, x, z, 40) * std::f32::consts::TAU;
            for i in 0..n {
                let a = turn + i as f32 / n as f32 * std::f32::consts::TAU;
                let paint = Look(if hash(f, x, z, 50 + i) < 0.5 { pal::BARREL_A } else { pal::BARREL_B }, Pattern::Paint);
                let looks: Vec<Look> = BARREL.looks.iter().map(|&l| if l.1 == Pattern::Paint { paint } else { l }).collect();
                let barrel = Profile { pts: BARREL.pts, looks: &looks };
                let c = ring(centre + Vec2::from_angle(a) * BARREL_SPREAD, BARREL_RADIUS, BARREL_SIDES);
                m.loft(&c, floor_y, 1.0, |_| &barrel);
                let (out, top) = *BARREL.pts.last().unwrap();
                m.cap(&c, floor_y + top, out, paint);
            }
        }
        Kind::Tank => {
            let c = ring(centre, TANK_RADIUS, BARREL_SIDES);
            m.loft(&c, floor_y, 1.0, |_| &TANK);
            let (out, top) = *TANK.pts.last().unwrap();
            m.cap(&c, floor_y + top, out, STEEL);
        }
        Kind::Terminal => {
            let c = square(centre, TERMINAL_HALF, twist(60));
            m.loft(&c, floor_y, 1.0, |_| &TERMINAL);
            let (out, top) = *TERMINAL.pts.last().unwrap();
            m.cap(&c, floor_y + top, out, SCREEN);
        }
        Kind::Machine => {
            let c = subdivide(&square(centre, MACHINE_HALF, twist(70)), MACHINE_PANELS);
            boxed(m, &c, floor_y, 1.0, MACHINE_PANELS, &MACHINE_SIDE, &MACHINE_CORNER);
            m.cap(&c, floor_y + MACHINE_SIDE.pts.last().unwrap().1, 0.0, DARK_STEEL);
        }
        Kind::Locker => {
            let c = subdivide(&square(centre, LOCKER_HALF, twist(80)), LOCKER_PANELS);
            boxed(m, &c, floor_y, 1.0, LOCKER_PANELS, &LOCKER_SIDE, &LOCKER_CORNER);
            m.cap(&c, floor_y + LOCKER_SIDE.pts.last().unwrap().1, 0.02, STEEL);
        }
        Kind::Planter => {
            let c = square(centre, PLANTER_HALF, twist(90));
            m.loft(&c, floor_y, 1.0, |_| &PLANTER);
            let (out, top) = *PLANTER.pts.last().unwrap();
            m.cap(&c, floor_y + top, out, SOIL);
            // leaves: a few overlapping blobs of two greens, sized and placed by hash
            for i in 0..PLANTER_LEAVES {
                let off = Vec2::new(hash(f, x, z, 100 + i) - 0.5, hash(f, x, z, 110 + i) - 0.5) * PLANTER_HALF * 1.2;
                let r = 0.12 + 0.1 * hash(f, x, z, 120 + i);
                let col = if hash(f, x, z, 130 + i) < 0.5 { pal::LEAF } else { pal::LEAF_DARK };
                let at = centre + off;
                m.sphere(glam::Vec3::new(at.x, floor_y + top + r * 0.8, at.y), r, 3, 6, col);
            }
        }
    }
}
