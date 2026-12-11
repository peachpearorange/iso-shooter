//! Every tunable number lives here.

// Rendering
// smallest low-res view; the image grows past it to fill the window at a whole-number scale
pub const LOW_W: u32 = 480;
pub const LOW_H: u32 = 270;
pub const MARGIN: u32 = 1;
pub const TEXELS_PER_UNIT: f32 = 32.0;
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
pub const STAR_DENSITY: f32 = 0.006; // fraction of space pixels that are stars

// Station geometry
pub const FLOOR_SPACING: f32 = 3.0;
pub const WALL_HEIGHT: f32 = 1.5;
pub const SLAB_THICKNESS: f32 = 0.3;
pub const WALL_SUBDIV: usize = 4; // pieces per tile edge when sweeping wall profiles
pub const WALL_RIB_SPACING: f32 = 3.0;
pub const WALL_RIB_OUT: f32 = 0.1;
pub const WINDOW_CHANCE: f32 = 0.35; // per bay that has space behind it

// Props
pub const PROP_CORNER_CHANCE: f32 = 0.6;
pub const PROP_WALL_CHANCE: f32 = 0.12;
// prop kinds in weight order: crates, barrels, tank, terminal, machine, locker, planter
pub const PROP_WEIGHTS: [f32; 7] = [0.4, 0.2, 0.12, 0.12, 0.16, 0.0, 0.0]; // outside any room (hand-made levels)
/// Per room theme (Storage, Engineering, Control, Quarters, Hydroponics, Hangar):
/// wall-chance multiplier, chance of a prop on an open tile away from walls, kind weights.
pub const THEME_PROPS: [(f32, f32, [f32; 7]); 6] = [
    (1.5, 0.08, [0.7, 0.25, 0.05, 0.0, 0.0, 0.0, 0.0]),
    (1.2, 0.03, [0.1, 0.2, 0.25, 0.05, 0.4, 0.0, 0.0]),
    (1.0, 0.0, [0.05, 0.0, 0.0, 0.7, 0.15, 0.1, 0.0]),
    (1.0, 0.0, [0.15, 0.0, 0.0, 0.05, 0.0, 0.6, 0.2]),
    (1.3, 0.1, [0.1, 0.1, 0.05, 0.0, 0.0, 0.0, 0.75]),
    (0.8, 0.0, [0.45, 0.3, 0.2, 0.0, 0.05, 0.0, 0.0]),
];
/// Odds of each theme for a generated room that isn't the hangar (Storage..Hydroponics).
pub const THEME_WEIGHTS: [f32; 5] = [0.3, 0.25, 0.15, 0.15, 0.15];
pub const PROP_KEEP_OUT: f32 = 1.6; // from spawns, pads, doors
pub const CRATE_SIZE: f32 = 0.8;
pub const CRATE_SHRINK: f32 = 0.12; // each crate up the stack is this much smaller
pub const PROP_YAW_JITTER: f32 = 0.5; // radians
pub const CRATE_MAX_STACK: u32 = 3;
pub const CRATE_BOARDS: usize = 5; // pieces per crate side; the end ones are corner boards
pub const BARREL_RADIUS: f32 = 0.2;
pub const BARREL_SIDES: usize = 12;
pub const BARREL_SPREAD: f32 = 0.2;
pub const TANK_RADIUS: f32 = 0.3;
pub const TERMINAL_HALF: f32 = 0.25;
pub const MACHINE_HALF: f32 = 0.4;
pub const LOCKER_HALF: f32 = 0.3;
pub const LOCKER_PANELS: usize = 3;
pub const PLANTER_HALF: f32 = 0.42;
pub const PLANTER_LEAVES: u32 = 5;
pub const MACHINE_PANELS: usize = 4;

// Player
pub const PLAYER_RADIUS: f32 = 0.3;
pub const PLAYER_SPEED: f32 = 5.0;
pub const PLAYER_MAX_HEALTH: i32 = 5;
pub const DASH_SPEED: f32 = 16.0;
pub const DASH_SECS: f32 = 0.15;
pub const DASH_COOLDOWN: f32 = 0.6;
pub const DASH_DAMAGE: i32 = 2; // to each enemy the dash runs into, once per dash
pub const DASH_HIT_REACH: f32 = 0.15; // beyond the player's radius: crates and enemies this close are hit
pub const GRAVITY: f32 = 25.0;
pub const FALL_RESPAWN_DEPTH: f32 = 10.0; // below the lowest floor

// Weapons
pub const BLASTER_INTERVAL: f32 = 0.12;
pub const BLASTER_SPEED: f32 = 18.0;
pub const BLASTER_DAMAGE: i32 = 1;
pub const BLASTER_RANGE: f32 = 14.0;
pub const BLASTER_HEIGHT: f32 = 0.7;
pub const PROJECTILE_RADIUS: f32 = 0.2;
pub const BOMB_INTERVAL: f32 = 0.7;
pub const BOMB_RANGE: f32 = 8.0;
pub const BOMB_SPEED: f32 = 9.0; // horizontal
pub const BOMB_ARC: f32 = 1.5; // peak height of the lob
pub const BOMB_RADIUS: f32 = 0.18;
pub const BOMB_BLAST_RADIUS: f32 = 1.8;
pub const BOMB_DAMAGE: i32 = 3;
pub const EXPLOSION_SECS: f32 = 0.2;
// per weapon: blaster, bomb glove
pub const START_AMMO: [u32; 2] = [60, 5];
pub const MAX_AMMO: [u32; 2] = [120, 10];
pub const AMMO_PICKUP: [u32; 2] = [30, 3];
pub const ENEMY_SHOT_RADIUS: f32 = 0.25;

// Enemies
pub const PERCEIVE_RADIUS: f32 = 12.0; // how far enemies see, given a clear line
pub const ENEMY_MEMORY: f32 = 5.0; // seconds an enemy keeps heading for where it last saw or heard the player
pub const NOISE_SHOT: f32 = 9.0; // enemies on the floor within this hear a blaster shot or bomb throw, through walls
pub const NOISE_BLAST: f32 = 14.0; // ... and an explosion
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
pub const BOLTS_PER_CRATE: u32 = 4;
pub const CRATE_AMMO_CHANCE: f32 = 0.5; // otherwise bolts

// Touch controls, in low-res pixels
pub const STICK_RADIUS: f32 = 50.0; // full walk speed and aim-stick firing once the thumb reaches this
pub const BOMB_TOUCH_RANGE: f32 = 5.0; // world units: where a bomb lands when aimed by stick
pub const BUTTON_SIZE: f32 = 40.0;
pub const TOUCH_RIGHT_INSET: f32 = 40.0; // keeps right-edge touch controls clear of the Android navigation bar
pub const WEAPON_TEXT_SCALE: i32 = 2; // weapon name and ammo
pub const BUTTON_TEXT_SCALE: i32 = 2; // button labels drawn at this many pixels per font pixel
pub const STICK_KNOB_RADIUS: f32 = 8.0;
pub const WHEEL_RADIUS: f32 = 50.0;

// Shuttles: footprint in tiles (width along x, length along z)
pub const SHUTTLE_W: i32 = 3;
pub const SHUTTLE_L: i32 = 5;
pub const SHUTTLE_DOOR_SECS: f32 = 0.6; // the ramp closing behind you, or opening when you arrive
pub const FLIGHT_SECS: f32 = 3.0; // the trip through space
pub const FLIGHT_STAR_SPEED: f32 = 160.0; // low-res pixels per second the stars stream past
pub const FLIGHT_BOB: f32 = 0.06; // how far the shuttle rises and falls in flight
pub const RAMP_OPEN: f32 = 0.38; // ramp angle below level when down (radians)

// Station generator
pub const GEN_MIN_LEAF: i32 = 8; // space splits never leave a part narrower than this
pub const GEN_MAX_LEAF: i32 = 16; // parts longer than this are split again
pub const GEN_ROOM_MARGIN: i32 = 2; // up to this much void is left around a room inside its part
pub const GEN_CORRIDOR_WIDTH: i32 = 2;
pub const GEN_UPPER_SHRINK: f32 = 0.18; // each floor up loses this fraction of the width and depth on each side
pub const GEN_ELEVATORS: usize = 2; // pairs between each floor and the next
pub const GEN_SHAFT_CHANCE: f32 = 0.35; // an upper room gets a drop shaft to the floor below
pub const GEN_ENEMY_AREA: f32 = 45.0; // floor tiles per enemy, on average
pub const GEN_ENEMY_CLEAR: f32 = 9.0; // no enemies this close to the arrival point
pub const GEN_DRONE_CHANCE: f32 = 0.4;
pub const GEN_CHECKPOINT_CHANCE: f32 = 0.2; // a room gets a checkpoint pad

// Feedback visuals
pub const MOVE_MARK_LEN: f32 = 0.6; // floor bar at full walk speed, starting at the player's edge
pub const MOVE_MARK_WIDTH: f32 = 0.08;
pub const AIM_LINE_LEN: f32 = 2.0; // at a full aim-stick throw
pub const AIM_LINE_WIDTH: f32 = 0.04;
pub const HIT_FLASH_SECS: f32 = 0.1; // a hit player or enemy is drawn white this long
pub const DEBRIS_COUNT: usize = 8; // chunks flung from a broken crate
pub const DEBRIS_SIZE: f32 = 0.22;
pub const DEBRIS_SPEED: f32 = 2.5;
pub const DEBRIS_UP: f32 = 3.0;
pub const DEBRIS_SECS: f32 = 0.6;

// Shadows
pub const SHADOW_LIFT: f32 = 0.02;
