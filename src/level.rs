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
    pub kind: EnemyKind,
    pub x: f32,
    pub z: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Arena {
    pub floor: usize,
    /// Tile rectangle (x0, z0, x1, z1), end exclusive.
    pub zone: (f32, f32, f32, f32),
    pub doors: Vec<(i32, i32)>,
    pub waves: Vec<Vec<Spawn>>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct LevelFile {
    pub floors: Vec<Vec<String>>,
    pub player_start: Spot,
    pub checkpoints: Vec<Spot>,
    pub elevators: Vec<(Spot, Spot)>,
    pub arenas: Vec<Arena>,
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
    pub fn load(path: &str) -> Level {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("reading {path}: {e}"));
        let file: LevelFile = ron::from_str(&text).unwrap_or_else(|e| panic!("parsing {path}: {e}"));
        let floors = file
            .floors
            .iter()
            .map(|rows| rows.iter().map(|r| r.chars().map(parse_tile).collect()).collect())
            .collect();
        let mut level = Level { file, floors, props: vec![], prop_tiles: Default::default() };
        level.props = crate::props::place(&level);
        level.prop_tiles = level.props.iter().map(|p| (p.floor, p.x, p.z)).collect();
        level
    }

    /// Walls and props block movement and shots.
    pub fn solid(&self, floor: usize, x: i32, z: i32) -> bool {
        self.tile(floor, x, z) == Tile::Wall || self.prop_tiles.contains(&(floor, x, z))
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
