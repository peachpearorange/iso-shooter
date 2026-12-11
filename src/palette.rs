//! The fixed palette. Every colour in the game comes from here.

const fn rgb(hex: u32) -> [f32; 3] {
    [((hex >> 16) & 255) as f32 / 255.0, ((hex >> 8) & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0]
}

pub const SPACE: [f32; 3] = rgb(0x1a1c3a);
pub const SHADOW: [f32; 3] = rgb(0x2a2340);
pub const FLOOR: [f32; 3] = rgb(0x8fa3c4);
pub const WALL: [f32; 3] = rgb(0x5b6ee1);
pub const WALL_TRIM: [f32; 3] = rgb(0x3d4a9e);
pub const WOOD: [f32; 3] = rgb(0xc8894a);
pub const WOOD_DARK: [f32; 3] = rgb(0x8f5a2e);
pub const BARREL_A: [f32; 3] = rgb(0xe8452c);
pub const BARREL_B: [f32; 3] = rgb(0x2fb8a6);
pub const TANK: [f32; 3] = rgb(0xf2e6c9);
pub const MACHINE: [f32; 3] = rgb(0xf0b52a);
pub const SCREEN: [f32; 3] = rgb(0x5cff9d);
pub const WALL_PLATE: [f32; 3] = rgb(0x6a78c8);
pub const PIPE: [f32; 3] = rgb(0xd9824b);
pub const STAR: [f32; 3] = rgb(0xfff8e0);
pub const BOMB: [f32; 3] = rgb(0xff8a1f);
pub const EXPLOSION: [f32; 3] = rgb(0xfff07a);
pub const GRATE: [f32; 3] = rgb(0x8890a8);
pub const ELEVATOR: [f32; 3] = rgb(0x3ee08f);
pub const CHECKPOINT: [f32; 3] = rgb(0x40c8ff);
pub const PLAYER_BODY: [f32; 3] = rgb(0xff9b26);
pub const PLAYER_SKIN: [f32; 3] = rgb(0xffd48a);
pub const METAL: [f32; 3] = rgb(0x9aa0b8);
pub const CHARGER: [f32; 3] = rgb(0xd83a8f);
pub const DRONE: [f32; 3] = rgb(0x9b4dff);
pub const EYE: [f32; 3] = rgb(0xfff25c);
pub const PLAYER_SHOT: [f32; 3] = rgb(0x6dfffb);
pub const LOCKER: [f32; 3] = rgb(0x7d8fa3);
pub const SOIL: [f32; 3] = rgb(0x4a3524);
pub const LEAF: [f32; 3] = rgb(0x5dbb4f);
pub const LEAF_DARK: [f32; 3] = rgb(0x3a8a3f);
pub const SHUTTLE_HULL: [f32; 3] = rgb(0xdfe4ea);
pub const SHUTTLE_STRIPE: [f32; 3] = rgb(0xe06a2c);
pub const SHUTTLE_GLASS: [f32; 3] = rgb(0x1e2a3c);
pub const SHUTTLE_PAD: [f32; 3] = rgb(0xffb000);
pub const MOVE_MARK: [f32; 3] = rgb(0xffa830);
pub const MOVE_MARK_FULL: [f32; 3] = rgb(0x4dff6a);
pub const AIM_LINE: [f32; 3] = rgb(0xffffff);
pub const AIM_LINE_FIRE: [f32; 3] = rgb(0xff3030);
pub const ENEMY_SHOT: [f32; 3] = rgb(0xff3b3b);
pub const BOLT: [f32; 3] = rgb(0xffe14d);
pub const HUD_HEALTH: [f32; 3] = rgb(0xff4d6d);
pub const HUD_TEXT: [f32; 3] = rgb(0xffffff);
