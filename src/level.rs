//! Level data (RON) and tile-grid queries.

use crate::tuning::*;
use glam::{Vec2, Vec3};
use serde::Deserialize;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
    Floor,
    Wall,
    Grate,
    Void,
}

#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Spot {
    pub floor: usize,
    pub x: f32,
    pub z: f32,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum EnemyKind {
    Charger,
    Drone,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Spawn {
    pub floor: usize,
    pub kind: EnemyKind,
    pub x: f32,
    pub z: f32,
}

/// What a room is for; it decides which props fill it.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Storage,
    Engineering,
    Control,
    Quarters,
    Hydroponics,
    Hangar,
}

/// A room's floor area, tiles [x0, x1) x [z0, z1).
#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Room {
    pub floor: usize,
    pub x0: i32,
    pub z0: i32,
    pub x1: i32,
    pub z1: i32,
    pub theme: Theme,
}

impl Room {
    pub fn contains(&self, f: usize, x: i32, z: i32) -> bool {
        f == self.floor && x >= self.x0 && x < self.x1 && z >= self.z0 && z < self.z1
    }
}

/// A parked shuttle: it covers SHUTTLE_W x SHUTTLE_L tiles from (x, z), nose
/// towards -z. Its ramp comes down onto the tile behind its middle, and the
/// tile just inside, at the middle of its tail, can be walked into.
#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Shuttle {
    pub floor: usize,
    pub x: i32,
    pub z: i32,
}

impl Shuttle {
    /// The solid part: the footprint except the walk-in tile.
    pub fn covers(&self, f: usize, x: i32, z: i32) -> bool {
        let inside = f == self.floor && x >= self.x && x < self.x + SHUTTLE_W && z >= self.z && z < self.z + SHUTTLE_L;
        inside && (x, z) != (self.x + SHUTTLE_W / 2, self.z + SHUTTLE_L - 1)
    }

    /// The walk-in tile inside the tail.
    pub fn entry(&self) -> Spot {
        Spot { floor: self.floor, x: self.x as f32 + SHUTTLE_W as f32 / 2.0, z: (self.z + SHUTTLE_L) as f32 - 0.5 }
    }

    /// The tile the ramp comes down onto.
    pub fn door(&self) -> Spot {
        Spot { z: self.entry().z + 1.0, ..self.entry() }
    }

    /// The tile past the ramp: where a new arrival's checkpoint is.
    pub fn outside(&self) -> Spot {
        Spot { z: self.entry().z + 2.0, ..self.entry() }
    }

    /// Centre of the footprint at floor level.
    pub fn centre(&self) -> Vec3 {
        Vec3::new(self.x as f32 + SHUTTLE_W as f32 / 2.0, floor_y(self.floor), self.z as f32 + SHUTTLE_L as f32 / 2.0)
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct LevelFile {
    pub floors: Vec<Vec<String>>,
    pub player_start: Spot,
    pub checkpoints: Vec<Spot>,
    pub elevators: Vec<(Spot, Spot)>,
    pub enemies: Vec<Spawn>,
    #[serde(default)]
    pub rooms: Vec<Room>,
    #[serde(default)]
    pub shuttle: Option<Shuttle>,
}

pub struct Level {
    pub file: LevelFile,
    pub floors: Vec<Vec<Vec<Tile>>>, // [floor][z][x]
    pub props: Vec<crate::props::Prop>,
    prop_tiles: std::collections::HashSet<(usize, i32, i32)>,
}

pub fn floor_y(floor: usize) -> f32 {
    floor as f32 * FLOOR_SPACING
}

pub fn spot_pos(s: &Spot) -> Vec3 {
    Vec3::new(s.x, floor_y(s.floor), s.z)
}

fn parse_tile(c: char) -> Tile {
    match c {
        '.' => Tile::Floor,
        '#' => Tile::Wall,
        '=' => Tile::Grate,
        ' ' => Tile::Void,
        other => panic!("unknown tile char {other:?}"),
    }
}

impl Level {
    pub fn parse(text: &str) -> Level {
        Level::new(ron::from_str(text).unwrap_or_else(|e| panic!("parsing level: {e}")))
    }

    pub fn new(file: LevelFile) -> Level {
        let floors = file
            .floors
            .iter()
            .map(|rows| rows.iter().map(|r| r.chars().map(parse_tile).collect()).collect())
            .collect();
        let mut level = Level { file, floors, props: vec![], prop_tiles: Default::default() };
        level.props = crate::props::place(&level);
        level.prop_tiles = level.props.iter().filter(|p| !p.breakable()).map(|p| (p.floor, p.x, p.z)).collect();
        level
    }

    /// Walls, fixed props and the shuttle block movement and shots (crates
    /// are tracked by the game, since they break).
    pub fn solid(&self, floor: usize, x: i32, z: i32) -> bool {
        self.tile(floor, x, z) == Tile::Wall
            || self.prop_tiles.contains(&(floor, x, z))
            || self.file.shuttle.is_some_and(|s| s.covers(floor, x, z))
    }

    pub fn room_at(&self, f: usize, x: i32, z: i32) -> Option<&Room> {
        self.file.rooms.iter().find(|r| r.contains(f, x, z))
    }

    pub fn tile(&self, floor: usize, x: i32, z: i32) -> Tile {
        if x < 0 || z < 0 {
            return Tile::Void;
        }
        self.floors
            .get(floor)
            .and_then(|f| f.get(z as usize))
            .and_then(|row| row.get(x as usize))
            .copied()
            .unwrap_or(Tile::Void)
    }

    pub fn tile_at(&self, floor: usize, p: Vec2) -> Tile {
        self.tile(floor, p.x.floor() as i32, p.y.floor() as i32)
    }

    /// Height of the highest walkable surface at or below `y` under `p`, if any.
    pub fn ground_below(&self, p: Vec2, y: f32) -> Option<f32> {
        (0..self.floors.len())
            .rev()
            .filter(|&f| floor_y(f) <= y + 0.01)
            .find(|&f| matches!(self.tile_at(f, p), Tile::Floor | Tile::Grate))
            .map(floor_y)
    }

    /// The floor whose surface is at or below `y`.
    pub fn floor_of(&self, y: f32) -> usize {
        ((y + 0.01) / FLOOR_SPACING).floor().clamp(0.0, (self.floors.len() - 1) as f32) as usize
    }
}

/// Push a circle out of solid tiles. `solid` decides which tiles block.
pub fn collide(p: Vec2, r: f32, solid: impl Fn(i32, i32) -> bool) -> Vec2 {
    let mut p = p;
    for _ in 0..2 {
        let (x0, x1) = ((p.x - r).floor() as i32, (p.x + r).floor() as i32);
        let (z0, z1) = ((p.y - r).floor() as i32, (p.y + r).floor() as i32);
        for z in z0..=z1 {
            for x in x0..=x1 {
                if !solid(x, z) {
                    continue;
                }
                let closest = p.clamp(Vec2::new(x as f32, z as f32), Vec2::new(x as f32 + 1.0, z as f32 + 1.0));
                let d = p - closest;
                let len = d.length();
                if len < r {
                    p = if len > 1e-5 {
                        closest + d / len * r
                    } else {
                        // centre inside the tile: push out along the shortest axis
                        let c = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
                        let o = p - c;
                        if o.x.abs() > o.y.abs() {
                            Vec2::new(c.x + o.x.signum() * (0.5 + r), p.y)
                        } else {
                            Vec2::new(p.x, c.y + o.y.signum() * (0.5 + r))
                        }
                    };
                }
            }
        }
    }
    p
}
