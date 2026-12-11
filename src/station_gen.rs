//! Station generator: splits each floor's area into parts, puts a room in
//! each part and joins sibling parts with corridors (so every floor is one
//! connected piece), stacks smaller floors on top joined by elevators and
//! drop shafts, then scatters themes, enemies and checkpoints by seed.

use crate::level::{EnemyKind, LevelFile, Room, Shuttle, Spawn, Spot, Theme};
use crate::tuning::*;
use std::collections::HashSet;

pub struct Params {
    pub seed: u32,
    pub w: i32,
    pub h: i32,
    pub floors: usize,
}

struct Rng(u32);

impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    /// Whole number in [a, b).
    fn range(&mut self, a: i32, b: i32) -> i32 {
        a + ((self.f() * (b - a) as f32) as i32).min(b - a - 1)
    }

    fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.range(0, v.len() as i32) as usize]
    }
}

/// Tiles [x0, x1) x [z0, z1).
#[derive(Clone, Copy)]
struct Rect {
    x0: i32,
    z0: i32,
    x1: i32,
    z1: i32,
}

impl Rect {
    fn w(&self) -> i32 {
        self.x1 - self.x0
    }
    fn h(&self) -> i32 {
        self.z1 - self.z0
    }
    fn centre(&self) -> (i32, i32) {
        ((self.x0 + self.x1) / 2, (self.z0 + self.z1) / 2)
    }
    fn shrink(&self, m: i32) -> Rect {
        Rect { x0: self.x0 + m, z0: self.z0 + m, x1: self.x1 - m, z1: self.z1 - m }
    }
    fn tiles(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        (self.z0..self.z1).flat_map(move |z| (self.x0..self.x1).map(move |x| (x, z)))
    }
}

/// Split `r` until no part is longer than GEN_MAX_LEAF; push each part's room
/// to `rooms` and carve a corridor between the closest rooms of the two
/// halves of every split. Returns the indices of the rooms made.
fn split(r: Rect, rng: &mut Rng, rooms: &mut Vec<Rect>, grid: &mut Grid) -> Vec<usize> {
    let along_x = r.w() >= r.h();
    let len = if along_x { r.w() } else { r.h() };
    if len <= GEN_MAX_LEAF || len < 2 * GEN_MIN_LEAF {
        let m = |rng: &mut Rng| rng.range(1, GEN_ROOM_MARGIN + 1);
        let room = Rect { x0: r.x0 + m(rng), z0: r.z0 + m(rng), x1: r.x1 - m(rng), z1: r.z1 - m(rng) };
        for (x, z) in room.tiles() {
            grid.set(x, z);
        }
        rooms.push(room);
        return vec![rooms.len() - 1];
    }
    let cut = rng.range(GEN_MIN_LEAF, len - GEN_MIN_LEAF + 1);
    let (a, b) = if along_x {
        (Rect { x1: r.x0 + cut, ..r }, Rect { x0: r.x0 + cut, ..r })
    } else {
        (Rect { z1: r.z0 + cut, ..r }, Rect { z0: r.z0 + cut, ..r })
    };
    let left = split(a, rng, rooms, grid);
    let right = split(b, rng, rooms, grid);
    let dist = |i: usize, j: usize| {
        let ((ax, az), (bx, bz)) = (rooms[i].centre(), rooms[j].centre());
        (ax - bx).abs() + (az - bz).abs()
    };
    let (i, j) = left.iter().flat_map(|&i| right.iter().map(move |&j| (i, j))).min_by_key(|&(i, j)| dist(i, j)).unwrap();
    corridor(rooms[i].centre(), rooms[j].centre(), rng.f() < 0.5, grid);
    [left, right].concat()
}

/// An L-shaped corridor GEN_CORRIDOR_WIDTH wide between two points.
fn corridor((ax, az): (i32, i32), (bx, bz): (i32, i32), x_first: bool, grid: &mut Grid) {
    let (cx, cz) = if x_first { (bx, az) } else { (ax, bz) };
    for ((x0, z0), (x1, z1)) in [((ax, az), (cx, cz)), ((cx, cz), (bx, bz))] {
        for x in x0.min(x1)..=x0.max(x1) {
            for z in z0.min(z1)..=z0.max(z1) {
                for d in 0..GEN_CORRIDOR_WIDTH {
                    for dd in 0..GEN_CORRIDOR_WIDTH {
                        grid.set(x + d, z + dd);
                    }
                }
            }
        }
    }
}

/// Floor tiles of one level of the station.
struct Grid {
    w: i32,
    h: i32,
    floor: HashSet<(i32, i32)>,
}

impl Grid {
    fn set(&mut self, x: i32, z: i32) {
        if x > 0 && z > 0 && x < self.w - 1 && z < self.h - 1 {
            self.floor.insert((x, z));
        }
    }
    fn is(&self, x: i32, z: i32) -> bool {
        self.floor.contains(&(x, z))
    }
}

/// A free tile of a room away from its walls, marked taken with its neighbours.
fn spot_in(rng: &mut Rng, f: usize, r: &Rect, taken: &mut HashSet<(usize, i32, i32)>) -> Option<Spot> {
    let inner = r.shrink(1);
    for _ in 0..20 {
        let (x, z) = (rng.range(inner.x0, inner.x1), rng.range(inner.z0, inner.z1));
        if !taken.contains(&(f, x, z)) {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    taken.insert((f, x + dx, z + dz));
                }
            }
            return Some(Spot { floor: f, x: x as f32 + 0.5, z: z as f32 + 0.5 });
        }
    }
    None
}

pub fn station(p: &Params) -> LevelFile {
    let mut rng = Rng(p.seed.wrapping_mul(0x9E37_79B9) | 1);
    let mut grids = vec![];
    let mut rooms: Vec<(usize, Rect)> = vec![];
    for f in 0..p.floors {
        let (mx, mz) = ((p.w as f32 * GEN_UPPER_SHRINK * f as f32) as i32, (p.h as f32 * GEN_UPPER_SHRINK * f as f32) as i32);
        let area = Rect { x0: mx, z0: mz, x1: p.w - mx, z1: p.h - mz };
        let mut grid = Grid { w: p.w, h: p.h, floor: HashSet::new() };
        let mut made = vec![];
        split(area, &mut rng, &mut made, &mut grid);
        rooms.extend(made.into_iter().map(|r| (f, r)));
        grids.push(grid);
    }

    // the hangar: the biggest ground-floor room the shuttle fits in, with
    // room around it; failing that, try another seed
    let fits = |r: &Rect| r.w() >= SHUTTLE_W + 4 && r.h() >= SHUTTLE_L + 5;
    let biggest = (0..rooms.len()).filter(|&i| rooms[i].0 == 0 && fits(&rooms[i].1)).max_by_key(|&i| rooms[i].1.w() * rooms[i].1.h());
    let Some(hangar) = biggest else {
        return station(&Params { seed: p.seed + 1000, ..*p });
    };
    let hr = rooms[hangar].1;
    let shuttle = Shuttle { floor: 0, x: hr.centre().0 - SHUTTLE_W / 2, z: hr.z0 + 1 };
    let arrival = shuttle.outside();
    let mut taken: HashSet<(usize, i32, i32)> = HashSet::new(); // tiles pads and spawns can't use
    for x in shuttle.x - 1..=shuttle.x + SHUTTLE_W {
        for z in shuttle.z - 1..=shuttle.z + SHUTTLE_L + 2 {
            taken.insert((0, x, z));
        }
    }

    // elevators between each floor and the next
    let mut elevators = vec![];
    for f in 0..p.floors.saturating_sub(1) {
        let (lower, upper): (Vec<_>, Vec<_>) = (
            rooms.iter().filter(|(rf, _)| *rf == f).map(|r| r.1).collect(),
            rooms.iter().filter(|(rf, _)| *rf == f + 1).map(|r| r.1).collect(),
        );
        for _ in 0..GEN_ELEVATORS {
            let (a, b) = (rng.pick(&lower), rng.pick(&upper));
            if let (Some(a), Some(b)) = (spot_in(&mut rng, f, &a, &mut taken), spot_in(&mut rng, f + 1, &b, &mut taken)) {
                elevators.push((a, b));
            }
        }
    }

    // drop shafts: a 2x2 hole in an upper room over floor below
    let mut shafts: Vec<(usize, i32, i32)> = vec![];
    for &(f, r) in rooms.iter().filter(|(f, _)| *f > 0) {
        if rng.f() >= GEN_SHAFT_CHANCE {
            continue;
        }
        let inner = r.shrink(2);
        if inner.w() < 2 || inner.h() < 2 {
            continue;
        }
        let (x, z) = (rng.range(inner.x0, inner.x1 - 1), rng.range(inner.z0, inner.z1 - 1));
        let hole = [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)];
        let clear = |&(hx, hz): &(i32, i32)| {
            grids[f - 1].is(hx, hz) && (-1..=1).all(|d| !taken.contains(&(f, hx + d, hz)) && !taken.contains(&(f - 1, hx, hz + d)))
        };
        if hole.iter().all(clear) {
            shafts.extend(hole.iter().map(|&(hx, hz)| (f, hx, hz)));
            for (hx, hz) in hole {
                for d in -1..=1 {
                    taken.insert((f, hx + d, hz));
                    taken.insert((f, hx, hz + d));
                    taken.insert((f - 1, hx + d, hz + d));
                }
            }
        }
    }

    // checkpoints: the arrival point, and some rooms
    let mut checkpoints = vec![arrival];
    for &(f, r) in &rooms {
        if rng.f() < GEN_CHECKPOINT_CHANCE {
            checkpoints.extend(spot_in(&mut rng, f, &r, &mut taken));
        }
    }

    // enemies: by room area, none near the arrival point
    let mut enemies = vec![];
    for &(f, r) in &rooms {
        let n = (r.w() * r.h()) as f32 / GEN_ENEMY_AREA * (0.5 + rng.f());
        for _ in 0..n.round() as usize {
            let Some(s) = spot_in(&mut rng, f, &r, &mut taken) else { continue };
            let near = f == 0 && (s.x - arrival.x).hypot(s.z - arrival.z) < GEN_ENEMY_CLEAR;
            if !near {
                let kind = if rng.f() < GEN_DRONE_CHANCE { EnemyKind::Drone } else { EnemyKind::Charger };
                enemies.push(Spawn { floor: f, kind, x: s.x, z: s.z });
            }
        }
    }

    // themes
    const THEMES: [Theme; 5] = [Theme::Storage, Theme::Engineering, Theme::Control, Theme::Quarters, Theme::Hydroponics];
    let rooms: Vec<Room> = rooms
        .iter()
        .enumerate()
        .map(|(i, &(floor, r))| {
            let theme = if i == hangar {
                Theme::Hangar
            } else {
                let mut roll = rng.f() * THEME_WEIGHTS.iter().sum::<f32>();
                THEMES[THEME_WEIGHTS.iter().position(|&w| { roll -= w; roll < 0.0 }).unwrap_or(0)]
            };
            Room { floor, x0: r.x0, z0: r.z0, x1: r.x1, z1: r.z1, theme }
        })
        .collect();

    // tiles: floor, then walls on every empty tile touching floor, then shafts
    let floors = (0..p.floors)
        .map(|f| {
            let g = &grids[f];
            (0..p.h)
                .map(|z| {
                    (0..p.w)
                        .map(|x| {
                            if shafts.contains(&(f, x, z)) {
                                ' '
                            } else if g.is(x, z) {
                                '.'
                            } else if (-1..=1).any(|dz| (-1..=1).any(|dx| g.is(x + dx, z + dz))) {
                                '#'
                            } else {
                                ' '
                            }
                        })
                        .collect()
                })
                .collect()
        })
        .collect();

    LevelFile { floors, player_start: arrival, checkpoints, elevators, enemies, rooms, shuttle: Some(shuttle) }
}
