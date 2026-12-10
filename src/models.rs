//! All models, generated in code: station geometry per floor, character
//! rigs with their poses, pickups, projectiles and blob shadows.

use crate::level::{floor_y, Level, Tile};
use crate::mesh::{MeshData, Vertex};
use crate::palette as pal;
use crate::tuning::*;
use glam::{Mat4, Vec3};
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
    pub floors: Vec<MeshId>,
    pub door: MeshId,
    pub player: Rig,
    pub charger: Rig,
    pub drone: Rig,
    pub player_shot: MeshId,
    pub enemy_shot: MeshId,
    pub bolt: MeshId,
    pub shadow: MeshId,
}

// Part indices used by the pose functions.
pub const TORSO: usize = 0;
pub const LEG_L: usize = 2;
pub const LEG_R: usize = 3;
pub const ARM_L: usize = 4;
pub const ARM_R: usize = 5;

pub fn build(level: &Level, store: &mut MeshStore) -> Models {
    let floors = (0..level.floors.len()).map(|f| store.add(floor_mesh(level, f))).collect();
    let door = store.build(|m| m.cuboid(Vec3::ZERO, Vec3::new(1.0, DOOR_HEIGHT, 1.0), pal::DOOR));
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
            m.block(Vec3::new(0.0, -0.42, 0.0), Vec3::new(0.06, 0.22, 0.06), pal::METAL); // wrench handle
            m.block(Vec3::new(0.0, -0.55, 0.0), Vec3::new(0.2, 0.08, 0.08), pal::METAL); // wrench head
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
        floors,
        door,
        player,
        charger,
        drone,
        player_shot: store.build(|m| m.sphere(Vec3::ZERO, PROJECTILE_RADIUS, 3, 6, pal::PLAYER_SHOT)),
        enemy_shot: store.build(|m| m.sphere(Vec3::ZERO, ENEMY_SHOT_RADIUS, 3, 6, pal::ENEMY_SHOT)),
        bolt: store.build(|m| m.cylinder(Vec3::new(0.0, -0.05, 0.0), 0.14, 0.1, 6, pal::BOLT)),
        shadow: store.build(|m| m.disc(1.0, 10, pal::SHADOW)),
    }
}

/// Static geometry for one floor, in world space.
fn floor_mesh(level: &Level, f: usize) -> MeshData {
    let mut m = MeshData::default();
    let y = floor_y(f);
    let rows = &level.floors[f];
    for (z, row) in rows.iter().enumerate() {
        for (x, &t) in row.iter().enumerate() {
            let (xi, zi) = (x as i32, z as i32);
            let n = |dx: i32, dz: i32| level.tile(f, xi + dx, zi + dz);
            let x0 = Vec3::new(x as f32, y, z as f32);
            // emit a side face only where the neighbour leaves it exposed
            let open = |covering: &dyn Fn(Tile) -> bool| {
                [!covering(n(-1, 0)), !covering(n(1, 0)), false, true, !covering(n(0, -1)), !covering(n(0, 1))]
            };
            match t {
                Tile::Floor => m.cuboid_faces(
                    x0 - Vec3::Y * SLAB_THICKNESS,
                    x0 + Vec3::new(1.0, 0.0, 1.0),
                    pal::FLOOR,
                    open(&|t| matches!(t, Tile::Floor | Tile::Wall)),
                ),
                Tile::Wall => m.cuboid_faces(
                    x0 - Vec3::Y * SLAB_THICKNESS,
                    x0 + Vec3::new(1.0, WALL_HEIGHT, 1.0),
                    pal::WALL,
                    open(&|t| t == Tile::Wall),
                ),
                Tile::Grate => {
                    for k in 0..3 {
                        let z0 = z as f32 + k as f32 / 3.0 + 0.08;
                        m.cuboid(Vec3::new(x as f32, y - 0.1, z0), Vec3::new(x as f32 + 1.0, y, z0 + 0.18), pal::GRATE);
                    }
                }
                Tile::Void => {}
            }
        }
    }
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
    m.bake_ao()
}

/// Pose state for a character, sampled at the stepped animation time.
pub struct PoseInput {
    pub t: f32,
    pub moving: bool,
    pub swing: Option<f32>,  // wrench swing progress 0..1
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

/// Player arms: the right holds the blaster forward; the left swings the wrench.
pub fn player_arms(p: &PoseInput, out: &mut [Mat4]) {
    out[ARM_R] = Mat4::from_rotation_x(-FRAC_PI_2);
    if let Some(s) = p.swing {
        out[ARM_L] = Mat4::from_rotation_y(1.3 - 2.6 * s) * Mat4::from_rotation_x(-FRAC_PI_2);
    }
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
