//! Every tunable number lives here.

// Rendering
pub const LOW_W: u32 = 480;
pub const LOW_H: u32 = 270;
pub const MARGIN: u32 = 1;
pub const TEXELS_PER_UNIT: f32 = 20.0;
pub const CAMERA_PITCH_DEG: f32 = 30.0;
pub const CAMERA_YAW_DEG: f32 = 45.0;
pub const CAMERA_DISTANCE: f32 = 60.0;
pub const CAMERA_NEAR: f32 = 1.0;
pub const CAMERA_FAR: f32 = 120.0;
pub const ROTATE_TWEEN_SECS: f32 = 0.2;
pub const LIGHT_DIR: [f32; 3] = [-0.45, -1.0, -0.3]; // world-fixed, points from light
pub const AMBIENT: f32 = 0.45;
pub const BAND_THRESHOLDS: [f32; 2] = [0.55, 0.85]; // light below [0] -> band 0, below [1] -> band 1
pub const BAND_LEVELS: [f32; 3] = [0.55, 0.78, 1.0];
pub const LOWER_FLOOR_DARKEN: f32 = 0.35; // per floor of depth
pub const LOWER_FLOOR_DESATURATE: f32 = 0.5; // per floor of depth
pub const AO_RAYS: usize = 16;
pub const AO_RADIUS: f32 = 0.5;
pub const AO_STRENGTH: f32 = 0.25; // darkening of a fully occluded vertex, applied after the bands
pub const WINDOW_SCALE: u32 = 3;
pub const ANIM_FPS: f32 = 12.0;

// Station geometry
pub const FLOOR_SPACING: f32 = 3.0;
pub const WALL_HEIGHT: f32 = 1.5;
pub const SLAB_THICKNESS: f32 = 0.3;
pub const DOOR_HEIGHT: f32 = 1.2;
pub const WALL_SUBDIV: usize = 4; // pieces per tile edge when sweeping wall profiles
pub const WALL_RIB_SPACING: f32 = 3.0;

// Props
pub const PROP_CORNER_CHANCE: f32 = 0.6;
pub const PROP_WALL_CHANCE: f32 = 0.12;
pub const PROP_BARREL_SHARE: f32 = 0.35;
pub const PROP_KEEP_OUT: f32 = 1.6; // from spawns, pads, doors
pub const CRATE_SIZE: f32 = 0.8;
pub const CRATE_SHRINK: f32 = 0.12; // each crate up the stack is this much smaller
pub const CRATE_YAW_JITTER: f32 = 0.5; // radians
pub const CRATE_MAX_STACK: u32 = 3;
pub const CRATE_BOARDS: usize = 5; // pieces per crate side; the end ones are corner boards
pub const BARREL_RADIUS: f32 = 0.2;
pub const BARREL_SIDES: usize = 12;
pub const BARREL_SPREAD: f32 = 0.2;

// Player
pub const PLAYER_RADIUS: f32 = 0.3;
pub const PLAYER_SPEED: f32 = 5.0;
pub const PLAYER_MAX_HEALTH: i32 = 5;
pub const DASH_SPEED: f32 = 16.0;
pub const DASH_SECS: f32 = 0.15;
pub const DASH_COOLDOWN: f32 = 0.6;
pub const GRAVITY: f32 = 25.0;
pub const FALL_RESPAWN_DEPTH: f32 = 10.0; // below the lowest floor

// Weapons
pub const BLASTER_INTERVAL: f32 = 0.12;
pub const BLASTER_SPEED: f32 = 18.0;
pub const BLASTER_DAMAGE: i32 = 1;
pub const BLASTER_RANGE: f32 = 14.0;
pub const BLASTER_HEIGHT: f32 = 0.7;
pub const WRENCH_RANGE: f32 = 1.4;
pub const WRENCH_ARC_DEG: f32 = 120.0;
pub const WRENCH_DAMAGE: i32 = 2;
pub const WRENCH_COOLDOWN: f32 = 0.35;
pub const PROJECTILE_RADIUS: f32 = 0.2;
pub const ENEMY_SHOT_RADIUS: f32 = 0.25;

// Enemies
pub const PERCEIVE_RADIUS: f32 = 12.0;
pub const CHARGER_RADIUS: f32 = 0.4;
pub const CHARGER_HEALTH: i32 = 4;
pub const CHARGER_SPEED: f32 = 4.0;
pub const CHARGER_ATTACK_RANGE: f32 = 1.3;
pub const CHARGER_HIT_RANGE: f32 = 1.6;
pub const CHARGER_WINDUP: f32 = 0.5;
pub const CHARGER_RECOVER: f32 = 0.6;
pub const DRONE_RADIUS: f32 = 0.35;
pub const DRONE_HEALTH: i32 = 3;
pub const DRONE_SPEED: f32 = 2.5;
pub const DRONE_HOVER: f32 = 1.3;
pub const DRONE_NEAR: f32 = 5.0;
pub const DRONE_FAR: f32 = 7.0;
pub const DRONE_FIRE_INTERVAL: f32 = 1.6;
pub const DRONE_SHOT_SPEED: f32 = 5.0;
pub const DRONE_SHOT_HEIGHT: f32 = 1.0;
pub const DRONE_SHOT_RANGE: f32 = 16.0;

// Bolts
pub const BOLTS_PER_ENEMY: u32 = 3;
pub const BOLT_SCATTER: f32 = 0.6;
pub const BOLT_MAGNET_RADIUS: f32 = 2.5;
pub const BOLT_MAGNET_SPEED: f32 = 9.0;
pub const BOLT_COLLECT_RADIUS: f32 = 0.4;
pub const BOLT_HEIGHT: f32 = 0.25;

// Shadows
pub const SHADOW_LIFT: f32 = 0.02;
