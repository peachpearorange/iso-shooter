//! Game state and simulation for one station.

use crate::level::{collide, floor_y, spot_pos, EnemyKind, Level, Tile};
use crate::models::{self, MeshId, Models, PoseInput};
use crate::tuning::*;
use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weapon {
    Blaster,
    Bomb,
}
pub const WEAPONS: [Weapon; 2] = [Weapon::Blaster, Weapon::Bomb];

impl Weapon {
    pub fn name(self) -> &'static str {
        match self {
            Weapon::Blaster => "BLASTER",
            Weapon::Bomb => "BOMB GLOVE",
        }
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// One frame of player intent, already in world (x, z) terms.
#[derive(Default)]
pub struct Input {
    pub dir: Vec2,     // movement, length 0..1
    pub aim: Vec2,     // facing direction (zero keeps the current facing)
    pub aim_amount: f32, // 0..1: how far the aim is pushed (drawn as the aim line's length)
    pub target: Vec3,  // where a lobbed bomb should land
    pub fire: bool,
    pub dash: bool,
}

pub struct Player {
    pub pos: Vec3,
    pub vel_y: f32,
    pub airborne: bool,
    pub facing: Vec2,
    pub moving: bool,
    pub health: i32,
    pub bolts: u32,
    pub weapon: Weapon,
    pub ammo: [u32; 2],
    dash_t: f32,
    dash_cd: f32,
    dash_dir: Vec2,
    fire_cd: f32,
    elevator_armed: bool,
    checkpoint: Vec3,
    // last input, for the move mark and aim line
    move_dir: Vec2,
    aim_amount: f32,
    firing: bool,
    hit_t: f32,
}

#[derive(PartialEq, Clone, Copy)]
enum ChargerState {
    Chase,
    Windup,
    Recover,
}

struct Enemy {
    kind: EnemyKind,
    pos: Vec3,
    facing: Vec2,
    moving: bool,
    health: i32,
    state: ChargerState,
    timer: f32,
    hit_t: f32,
    dash_hit: bool, // already hit by the current dash
    /// Where the player was last seen or heard, and how long until the enemy gives up on it.
    goal: Option<Vec2>,
    memory: f32,
}

struct Shot {
    pos: Vec3,
    vel: Vec2,
    from_player: bool,
    range: f32,
}

/// A lobbed bomb: flies from `from` to `to` on a parabola over `dur` seconds.
struct Bomb {
    from: Vec3,
    to: Vec3,
    t: f32,
    dur: f32,
}

impl Bomb {
    fn pos(&self) -> Vec3 {
        let k = (self.t / self.dur).min(1.0);
        self.from.lerp(self.to, k) + Vec3::Y * BOMB_ARC * 4.0 * k * (1.0 - k)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Pickup {
    Bolt,
    Ammo(Weapon),
}

pub struct Game {
    pub level: Level,
    pub player: Player,
    enemies: Vec<Enemy>,
    shots: Vec<Shot>,
    bombs: Vec<Bomb>,
    explosions: Vec<(Vec3, f32)>, // position, age
    pickups: Vec<(Pickup, Vec3)>,
    /// Intact breakable props, by tile: (floor, x, z) -> index into level.props.
    crates: HashMap<(usize, i32, i32), usize>,
    debris: Vec<(Vec3, Vec3, f32, f32)>, // position, velocity, age, floor height it lands on
    rng: u32,
    pub time: f32,
    /// Set once the shuttle door has closed behind the player.
    pub travel: bool,
    pub phase: Phase,
    /// Walking into the shuttle boards it only after the player has been
    /// outside it (so arriving doesn't board straight away).
    shuttle_armed: bool,
}

/// Normal play, or the world held still while the shuttle ramp closes
/// behind the player or opens to let them out (seconds so far).
#[derive(Clone, Copy, PartialEq)]
pub enum Phase {
    Play,
    Boarding(f32),
    Arriving(f32),
}

pub struct Draw {
    pub mesh: MeshId,
    pub model: Mat4,
    pub depth: f32, // floors below the current one
    pub unlit: bool,
    pub flash: bool, // drawn white: just hit
}

/// The shuttle hull and its ramp (0 down, 1 shut), placed by `root`.
pub fn shuttle_parts(m: &Models, root: Mat4, closed: f32) -> [(MeshId, Mat4); 2] {
    let angle = RAMP_OPEN + (-std::f32::consts::FRAC_PI_2 - RAMP_OPEN) * closed;
    [(m.shuttle, root), (m.ramp, root * Mat4::from_translation(models::RAMP_HINGE) * Mat4::from_rotation_x(angle))]
}

fn face(dir: Vec2) -> Quat {
    Quat::from_rotation_y(dir.x.atan2(dir.y))
}

fn stepped(t: f32) -> f32 {
    (t * ANIM_FPS).floor() / ANIM_FPS
}

fn enemy_radius(k: EnemyKind) -> f32 {
    match k {
        EnemyKind::Charger => CHARGER_RADIUS,
        EnemyKind::Drone => DRONE_RADIUS,
    }
}

impl Game {
    pub fn new(level: Level) -> Game {
        let start = spot_pos(&level.file.player_start);
        let enemies = level
            .file
            .enemies
            .iter()
            .map(|s| Enemy {
                kind: s.kind,
                pos: Vec3::new(s.x, floor_y(s.floor), s.z),
                facing: Vec2::Y,
                moving: false,
                health: if s.kind == EnemyKind::Charger { CHARGER_HEALTH } else { DRONE_HEALTH },
                state: ChargerState::Chase,
                timer: DRONE_FIRE_INTERVAL,
                hit_t: 0.0,
                dash_hit: false,
                goal: None,
                memory: 0.0,
            })
            .collect();
        let crates = level.props.iter().enumerate().filter(|(_, p)| p.breakable()).map(|(i, p)| ((p.floor, p.x, p.z), i)).collect();
        Game {
            player: Player {
                pos: start,
                vel_y: 0.0,
                airborne: false,
                facing: Vec2::Y,
                moving: false,
                health: PLAYER_MAX_HEALTH,
                bolts: 0,
                weapon: Weapon::Blaster,
                ammo: START_AMMO,
                dash_t: 0.0,
                dash_cd: 0.0,
                dash_dir: Vec2::Y,
                fire_cd: 0.0,
                elevator_armed: false,
                checkpoint: start,
                move_dir: Vec2::ZERO,
                aim_amount: 0.0,
                firing: false,
                hit_t: 0.0,
            },
            level,
            enemies,
            shots: vec![],
            bombs: vec![],
            explosions: vec![],
            pickups: vec![],
            debris: vec![],
            crates,
            rng: 0x2545_F491,
            time: 0.0,
            travel: false,
            phase: Phase::Play,
            shuttle_armed: true,
        }
    }

    fn random(&mut self) -> f32 {
        // xorshift32
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1 << 24) as f32
    }

    pub fn current_floor(&self) -> usize {
        self.level.floor_of(self.player.pos.y)
    }

    fn solid(&self, floor: usize, x: i32, z: i32) -> bool {
        self.level.solid(floor, x, z) || self.crates.contains_key(&(floor, x, z))
    }

    fn blocks_enemy(&self, floor: usize, x: i32, z: i32) -> bool {
        self.solid(floor, x, z) || self.level.tile(floor, x, z) == Tile::Void
    }

    pub fn select(&mut self, w: Weapon) {
        self.player.weapon = w;
    }

    pub fn update(&mut self, dt: f32, input: &Input) {
        self.time += dt;
        match self.phase {
            Phase::Boarding(t) => {
                self.phase = Phase::Boarding(t + dt);
                self.travel = t + dt >= SHUTTLE_DOOR_SECS;
                return;
            }
            Phase::Arriving(t) if t + dt < SHUTTLE_DOOR_SECS => {
                self.phase = Phase::Arriving(t + dt);
                return;
            }
            Phase::Arriving(_) => self.phase = Phase::Play,
            Phase::Play => {}
        }
        self.update_player(dt, input);
        self.update_enemies(dt);
        self.update_shots(dt);
        self.update_bombs(dt);
        self.update_pickups(dt);
        self.update_debris(dt);
        if self.player.health <= 0 || self.player.pos.y < -FALL_RESPAWN_DEPTH {
            self.respawn();
        }
    }

    fn update_player(&mut self, dt: f32, input: &Input) {
        let floor = self.current_floor();
        let p = &mut self.player;
        p.dash_cd -= dt;
        p.fire_cd -= dt;
        p.dash_t -= dt;
        p.hit_t -= dt;
        p.move_dir = input.dir.clamp_length_max(1.0);
        p.aim_amount = input.aim_amount;
        p.firing = input.fire;

        if p.airborne {
            // falling: controls locked until landing
            let prev_y = p.pos.y;
            p.vel_y -= GRAVITY * dt;
            p.pos.y += p.vel_y * dt;
            p.moving = false;
            if let Some(g) = self.level.ground_below(p.pos.xz(), prev_y)
                && p.pos.y <= g
            {
                p.pos.y = g;
                p.vel_y = 0.0;
                p.airborne = false;
            }
            return;
        }

        let dir = input.dir.clamp_length_max(1.0);
        p.moving = dir != Vec2::ZERO;
        if input.dash && p.dash_cd <= 0.0 {
            p.dash_t = DASH_SECS;
            p.dash_cd = DASH_COOLDOWN;
            p.dash_dir = if p.moving { dir.normalize() } else { p.facing };
            for e in &mut self.enemies {
                e.dash_hit = false;
            }
        }
        let p = &mut self.player;
        let dashing = p.dash_t > 0.0;
        let vel = if dashing { p.dash_dir * DASH_SPEED } else { dir * PLAYER_SPEED };
        let next = p.pos.xz() + vel * dt;
        if dashing {
            self.dash_hits(floor, next);
        }
        let xz = collide(next, PLAYER_RADIUS, |x, z| self.solid(floor, x, z));
        let p = &mut self.player;
        p.pos = Vec3::new(xz.x, p.pos.y, xz.y);
        if self.level.ground_below(xz, p.pos.y).is_none_or(|g| g < p.pos.y - 0.01) {
            p.airborne = true;
            p.dash_t = 0.0;
        }

        if input.aim != Vec2::ZERO {
            p.facing = input.aim.normalize();
        }
        let w = p.weapon.index();
        if input.fire && p.fire_cd <= 0.0 && p.ammo[w] > 0 {
            p.ammo[w] -= 1;
            let hand = p.pos.xz() + p.facing * 0.4;
            match p.weapon {
                Weapon::Blaster => {
                    p.fire_cd = BLASTER_INTERVAL;
                    self.shots.push(Shot {
                        pos: Vec3::new(hand.x, p.pos.y + BLASTER_HEIGHT, hand.y),
                        vel: p.facing * BLASTER_SPEED,
                        from_player: true,
                        range: BLASTER_RANGE,
                    });
                }
                Weapon::Bomb => {
                    p.fire_cd = BOMB_INTERVAL;
                    let reach = (input.target.xz() - p.pos.xz()).clamp_length_max(BOMB_RANGE);
                    let to = p.pos + Vec3::new(reach.x, 0.0, reach.y);
                    let from = Vec3::new(hand.x, p.pos.y + BLASTER_HEIGHT, hand.y);
                    let dur = reach.length().max(1.0) / BOMB_SPEED;
                    self.bombs.push(Bomb { from, to, t: 0.0, dur });
                }
            }
            let at = self.player.pos;
            self.noise(at, NOISE_SHOT);
        }

        // elevators: stepping onto a pad moves you to the other end
        let here = self.player.pos.xz();
        let on = |s: &crate::level::Spot| s.floor == floor && here.distance(Vec2::new(s.x, s.z)) < 0.45;
        let ride = self.level.file.elevators.iter().find_map(|(a, b)| {
            if on(a) {
                Some(*b)
            } else if on(b) {
                Some(*a)
            } else {
                None
            }
        });
        let p = &mut self.player;
        match ride {
            Some(dest) if p.elevator_armed => {
                p.pos = spot_pos(&dest);
                p.elevator_armed = false;
            }
            Some(_) => {}
            None => p.elevator_armed = true,
        }
        // walking into the shuttle boards it; the app flies on once the door shuts
        if let Some(s) = self.level.file.shuttle {
            let e = s.entry();
            let inside = e.floor == floor && here.x.floor() == e.x.floor() && here.y.floor() == e.z.floor();
            if inside && self.shuttle_armed {
                self.phase = Phase::Boarding(0.0);
            }
            self.shuttle_armed = !inside;
        }
        if let Some(c) = self.level.file.checkpoints.iter().find(|c| on(c)) {
            p.checkpoint = spot_pos(c);
        }
    }

    fn break_crate(&mut self, key: (usize, i32, i32)) {
        if self.crates.remove(&key).is_none() {
            return;
        }
        let at = Vec3::new(key.1 as f32 + 0.5, floor_y(key.0) + BOLT_HEIGHT, key.2 as f32 + 0.5);
        for _ in 0..DEBRIS_COUNT {
            let out = Vec2::from_angle(self.random() * std::f32::consts::TAU) * DEBRIS_SPEED * (0.5 + self.random());
            let up = DEBRIS_UP * (0.5 + self.random());
            self.debris.push((at, Vec3::new(out.x, up, out.y), 0.0, floor_y(key.0)));
        }
        if self.random() < CRATE_AMMO_CHANCE {
            let w = WEAPONS[(self.random() * WEAPONS.len() as f32) as usize % WEAPONS.len()];
            self.pickups.push((Pickup::Ammo(w), at));
        } else {
            self.drop_bolts(at, BOLTS_PER_CRATE);
        }
    }

    fn drop_bolts(&mut self, at: Vec3, n: u32) {
        for k in 0..n {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            let p = at.xz() + Vec2::from_angle(a) * BOLT_SCATTER;
            self.pickups.push((Pickup::Bolt, Vec3::new(p.x, at.y, p.y)));
        }
    }

    /// Nothing solid (walls, fixed props, the shuttle, crates) between two
    /// points on a floor, sampled every quarter tile.
    fn clear_line(&self, floor: usize, a: Vec2, b: Vec2) -> bool {
        let steps = (a.distance(b) * 4.0).ceil() as i32;
        (1..steps).all(|k| {
            let p = a.lerp(b, k as f32 / steps as f32);
            !self.solid(floor, p.x.floor() as i32, p.y.floor() as i32)
        })
    }

    /// Enemies on the floor of `at` within `radius` come to look.
    fn noise(&mut self, at: Vec3, radius: f32) {
        let f = self.level.floor_of(at.y);
        for e in self.enemies.iter_mut().filter(|e| self.level.floor_of(e.pos.y) == f && e.pos.xz().distance(at.xz()) < radius) {
            e.goal = Some(at.xz());
            e.memory = ENEMY_MEMORY;
        }
    }

    fn update_enemies(&mut self, dt: f32) {
        let floor = self.current_floor();
        let pp = self.player.pos;
        let invulnerable = self.player.dash_t > 0.0;
        let sees: Vec<bool> = self
            .enemies
            .iter()
            .map(|e| {
                self.level.floor_of(e.pos.y) == floor
                    && !self.player.airborne
                    && e.pos.xz().distance(pp.xz()) <= PERCEIVE_RADIUS
                    && self.clear_line(floor, e.pos.xz(), pp.xz())
            })
            .collect();
        let mut damage = 0;
        let mut moved = vec![];
        for (i, e) in self.enemies.iter_mut().enumerate() {
            e.hit_t -= dt;
            e.moving = false;
            e.timer -= dt;
            let ef = self.level.floor_of(e.pos.y);
            if sees[i] {
                e.goal = Some(pp.xz());
                e.memory = ENEMY_MEMORY;
            } else {
                // out of sight: head for where the player was, then give up
                e.memory -= dt;
                if let Some(g) = e.goal.filter(|&g| e.memory > 0.0 && g.distance(e.pos.xz()) > 0.5) {
                    let dir = (g - e.pos.xz()).normalize();
                    e.facing = dir;
                    let speed = match e.kind {
                        EnemyKind::Charger if e.state == ChargerState::Chase => CHARGER_SPEED,
                        EnemyKind::Charger => 0.0,
                        EnemyKind::Drone => DRONE_SPEED,
                    };
                    if e.kind == EnemyKind::Charger && e.state != ChargerState::Chase && e.timer <= 0.0 {
                        e.state = ChargerState::Chase;
                    }
                    if speed > 0.0 {
                        e.moving = true;
                        moved.push((i, e.pos.xz() + dir * speed * dt, ef));
                    }
                } else {
                    e.goal = None;
                }
                continue;
            }
            let to = pp.xz() - e.pos.xz();
            let dist = to.length();
            let dir = to / dist.max(1e-4);
            e.facing = dir;
            let step = match e.kind {
                EnemyKind::Charger => match e.state {
                    ChargerState::Chase if dist < CHARGER_ATTACK_RANGE => {
                        e.state = ChargerState::Windup;
                        e.timer = CHARGER_WINDUP;
                        Vec2::ZERO
                    }
                    ChargerState::Chase => dir * CHARGER_SPEED,
                    ChargerState::Windup if e.timer <= 0.0 => {
                        if dist < CHARGER_HIT_RANGE && !invulnerable {
                            damage += 1;
                        }
                        e.state = ChargerState::Recover;
                        e.timer = CHARGER_RECOVER;
                        Vec2::ZERO
                    }
                    ChargerState::Recover if e.timer <= 0.0 => {
                        e.state = ChargerState::Chase;
                        Vec2::ZERO
                    }
                    _ => Vec2::ZERO,
                },
                EnemyKind::Drone => {
                    if e.timer <= 0.0 {
                        e.timer = DRONE_FIRE_INTERVAL;
                        let o = e.pos.xz() + dir * 0.4;
                        self.shots.push(Shot {
                            pos: Vec3::new(o.x, e.pos.y + DRONE_SHOT_HEIGHT, o.y),
                            vel: dir * DRONE_SHOT_SPEED,
                            from_player: false,
                            range: DRONE_SHOT_RANGE,
                        });
                    }
                    if dist > DRONE_FAR {
                        dir * DRONE_SPEED
                    } else if dist < DRONE_NEAR {
                        -dir * DRONE_SPEED
                    } else {
                        Vec2::ZERO
                    }
                }
            };
            if step != Vec2::ZERO {
                e.moving = true;
                moved.push((i, e.pos.xz() + step * dt, ef));
            }
        }
        for (i, xz, ef) in moved {
            let r = enemy_radius(self.enemies[i].kind);
            let xz = collide(xz, r, |x, z| self.blocks_enemy(ef, x, z));
            let e = &mut self.enemies[i];
            e.pos = Vec3::new(xz.x, e.pos.y, xz.y);
        }
        self.hurt_player(damage);
    }

    /// A dash reaching `at` breaks the crates and hits the enemies it touches.
    fn dash_hits(&mut self, floor: usize, at: Vec2) {
        let reach = PLAYER_RADIUS + DASH_HIT_REACH;
        for e in self.enemies.iter_mut().filter(|e| !e.dash_hit && self.level.floor_of(e.pos.y) == floor) {
            if e.pos.xz().distance(at) < reach + enemy_radius(e.kind) {
                e.health -= DASH_DAMAGE;
                e.hit_t = HIT_FLASH_SECS;
                e.dash_hit = true;
            }
        }
        let touching = |&&(f, x, z): &&(usize, i32, i32)| {
            let nearest = at.clamp(Vec2::new(x as f32, z as f32), Vec2::new(x as f32 + 1.0, z as f32 + 1.0));
            f == floor && nearest.distance(at) < reach
        };
        let hit: Vec<_> = self.crates.keys().filter(touching).copied().collect();
        for c in hit {
            self.break_crate(c);
        }
    }

    /// The player arrives by shuttle, bringing health, bolts and weapons:
    /// they start inside it while the ramp opens; their checkpoint is just
    /// past the ramp.
    pub fn arrive(&mut self, from: &Player) {
        let Some(s) = self.level.file.shuttle else { return };
        let p = &mut self.player;
        (p.health, p.bolts, p.weapon, p.ammo) = (from.health, from.bolts, from.weapon, from.ammo);
        (p.pos, p.checkpoint, p.vel_y, p.airborne, p.dash_t) = (spot_pos(&s.entry()), spot_pos(&s.outside()), 0.0, false, 0.0);
        self.travel = false;
        self.phase = Phase::Arriving(0.0);
        self.shuttle_armed = false;
    }

    /// How far the shuttle ramp is closed, 0 (down) to 1 (shut).
    pub fn ramp_closed(&self) -> f32 {
        match self.phase {
            Phase::Play => 0.0,
            Phase::Boarding(t) => (t / SHUTTLE_DOOR_SECS).min(1.0),
            Phase::Arriving(t) => 1.0 - (t / SHUTTLE_DOOR_SECS).min(1.0),
        }
    }

    fn hurt_player(&mut self, damage: i32) {
        if damage > 0 {
            self.player.health -= damage;
            self.player.hit_t = HIT_FLASH_SECS;
        }
    }

    fn update_debris(&mut self, dt: f32) {
        for (pos, vel, age, ground) in &mut self.debris {
            vel.y -= GRAVITY * dt;
            *pos += *vel * dt;
            if pos.y < *ground + DEBRIS_SIZE / 2.0 {
                pos.y = *ground + DEBRIS_SIZE / 2.0;
                *vel = Vec3::ZERO;
            }
            *age += dt;
        }
        self.debris.retain(|d| d.2 < DEBRIS_SECS);
    }

    fn update_shots(&mut self, dt: f32) {
        let floor = self.current_floor();
        let pp = self.player.pos;
        let invulnerable = self.player.dash_t > 0.0 || self.player.airborne;
        let mut player_hits = 0;
        let mut crate_hits = vec![];
        let mut shots = std::mem::take(&mut self.shots);
        shots.retain_mut(|s| {
            let step = s.vel * dt;
            s.pos += Vec3::new(step.x, 0.0, step.y);
            s.range -= step.length();
            let sf = self.level.floor_of(s.pos.y);
            let tile = (sf, s.pos.x.floor() as i32, s.pos.z.floor() as i32);
            if s.from_player && self.crates.contains_key(&tile) {
                crate_hits.push(tile);
                return false;
            }
            if s.range <= 0.0 || self.solid(tile.0, tile.1, tile.2) {
                return false;
            }
            if s.from_player {
                if let Some(e) = self.enemies.iter_mut().find(|e| {
                    self.level.floor_of(e.pos.y) == sf
                        && e.pos.xz().distance(s.pos.xz()) < enemy_radius(e.kind) + PROJECTILE_RADIUS
                }) {
                    e.health -= BLASTER_DAMAGE;
                    e.hit_t = HIT_FLASH_SECS;
                    return false;
                }
            } else if sf == floor && pp.xz().distance(s.pos.xz()) < PLAYER_RADIUS + ENEMY_SHOT_RADIUS {
                if invulnerable {
                    return true;
                }
                player_hits += 1;
                return false;
            }
            true
        });
        self.shots = shots;
        for c in crate_hits {
            self.break_crate(c);
        }
        self.hurt_player(player_hits);
        self.remove_dead();
    }

    fn remove_dead(&mut self) {
        let dead: Vec<Vec3> = self.enemies.iter().filter(|e| e.health <= 0).map(|e| e.pos).collect();
        self.enemies.retain(|e| e.health > 0);
        for at in dead {
            self.drop_bolts(at + Vec3::Y * BOLT_HEIGHT, BOLTS_PER_ENEMY);
        }
    }

    fn update_bombs(&mut self, dt: f32) {
        for e in &mut self.explosions {
            e.1 += dt;
        }
        self.explosions.retain(|e| e.1 < EXPLOSION_SECS);
        for b in &mut self.bombs {
            b.t += dt;
        }
        let landed: Vec<Vec3> = self.bombs.iter().filter(|b| b.t >= b.dur).map(|b| b.to).collect();
        self.bombs.retain(|b| b.t < b.dur);
        for at in landed {
            self.explosions.push((at, 0.0));
            self.noise(at, NOISE_BLAST);
            let f = self.level.floor_of(at.y);
            for e in self.enemies.iter_mut().filter(|e| self.level.floor_of(e.pos.y) == f) {
                if e.pos.xz().distance(at.xz()) < BOMB_BLAST_RADIUS + enemy_radius(e.kind) {
                    e.health -= BOMB_DAMAGE;
                    e.hit_t = HIT_FLASH_SECS;
                }
            }
            let hit: Vec<_> = self
                .crates
                .keys()
                .filter(|&&(cf, x, z)| cf == f && Vec2::new(x as f32 + 0.5, z as f32 + 0.5).distance(at.xz()) < BOMB_BLAST_RADIUS + 0.5)
                .copied()
                .collect();
            for c in hit {
                self.break_crate(c);
            }
        }
        self.remove_dead();
    }

    fn update_pickups(&mut self, dt: f32) {
        let pp = self.player.pos;
        let floor = self.current_floor();
        let level = &self.level;
        let mut got = vec![];
        self.pickups.retain_mut(|(kind, b)| {
            if level.floor_of(b.y) != floor {
                return true;
            }
            let to = pp.xz() - b.xz();
            let d = to.length();
            if d < BOLT_COLLECT_RADIUS {
                got.push(*kind);
                return false;
            }
            if *kind == Pickup::Bolt && d < BOLT_MAGNET_RADIUS {
                let s = to / d * (BOLT_MAGNET_SPEED * dt).min(d);
                *b += Vec3::new(s.x, 0.0, s.y);
            }
            true
        });
        let p = &mut self.player;
        for k in got {
            match k {
                Pickup::Bolt => p.bolts += 1,
                Pickup::Ammo(w) => p.ammo[w.index()] = (p.ammo[w.index()] + AMMO_PICKUP[w.index()]).min(MAX_AMMO[w.index()]),
            }
        }
    }

    fn respawn(&mut self) {
        let p = &mut self.player;
        p.pos = p.checkpoint;
        p.health = PLAYER_MAX_HEALTH;
        p.airborne = false;
        p.vel_y = 0.0;
        p.elevator_armed = false;
        self.shots.clear();
        self.bombs.clear();
    }

    pub fn draws(&self, m: &Models) -> Vec<Draw> {
        let cur = self.current_floor();
        let mut out = vec![];
        for f in 0..=cur {
            let mesh = if f == cur { m.floors_cut[f] } else { m.floors_full[f] };
            out.push(Draw { mesh, model: Mat4::IDENTITY, depth: (cur - f) as f32, unlit: false, flash: false });
        }
        for &i in self.crates.values() {
            let f = self.level.props[i].floor;
            if let (true, Some(mesh)) = (f <= cur, m.crates[i]) {
                out.push(Draw { mesh, model: Mat4::IDENTITY, depth: (cur - f) as f32, unlit: false, flash: false });
            }
        }
        let lit = |mesh, model| Draw { mesh, model, depth: 0.0, unlit: false, flash: false };
        let unlit = |mesh, model| Draw { mesh, model, depth: 0.0, unlit: true, flash: false };
        let flashed = |mesh, model, hit_t: f32| Draw { mesh, model, depth: 0.0, unlit: false, flash: hit_t > 0.0 };
        // a flat bar on the ground plane at `at`, pointing along `dir`
        let bar = |mesh, at: Vec3, dir: Vec2, len: f32, width: f32| {
            unlit(mesh, Mat4::from_scale_rotation_translation(Vec3::new(width, 1.0, len), face(dir), at))
        };
        let shadow = |out: &mut Vec<Draw>, pos: Vec3, r: f32| {
            if let Some(g) = self.level.ground_below(pos.xz(), pos.y) {
                let at = Vec3::new(pos.x, g + SHADOW_LIFT, pos.z);
                out.push(unlit(m.shadow, Mat4::from_scale_rotation_translation(Vec3::splat(r), Quat::IDENTITY, at)));
            }
        };
        let t = stepped(self.time);
        let p = &self.player;
        let pin = PoseInput {
            t,
            moving: p.moving,
            windup: None,
            lunge: false,
            dash: p.dash_t > 0.0,
        };
        let mut pose = models::pose(m.player.len(), false, &pin);
        models::player_arms(&mut pose);
        let root = Mat4::from_rotation_translation(face(p.facing), p.pos);
        let shown = self.phase == Phase::Play;
        for (part, w) in m.player.iter().zip(models::rig_world(&m.player, root, &pose)).filter(|_| shown) {
            out.push(flashed(part.mesh, w, p.hit_t));
        }
        if shown {
            shadow(&mut out, p.pos, PLAYER_RADIUS * 1.2);
        }
        if let Some(s) = self.level.file.shuttle.filter(|s| s.floor <= cur) {
            let depth = (cur - s.floor) as f32;
            for (mesh, model) in shuttle_parts(m, Mat4::from_translation(s.centre()), self.ramp_closed()) {
                out.push(Draw { mesh, model, depth, unlit: false, flash: false });
            }
        }
        if shown && !p.airborne {
            let amount = p.move_dir.length();
            if amount > 0.0 {
                let dir = p.move_dir / amount;
                let at = p.pos + Vec3::new(dir.x, 0.0, dir.y) * PLAYER_RADIUS + Vec3::Y * SHADOW_LIFT * 2.0;
                let mesh = if amount >= 0.99 { m.bars[1] } else { m.bars[0] };
                out.push(bar(mesh, at, dir, amount * MOVE_MARK_LEN, MOVE_MARK_WIDTH));
            }
            if p.aim_amount > 0.0 {
                let hand = p.pos.xz() + p.facing * 0.4;
                let at = Vec3::new(hand.x, p.pos.y + BLASTER_HEIGHT, hand.y);
                let mesh = if p.firing { m.bars[3] } else { m.bars[2] };
                out.push(bar(mesh, at, p.facing, p.aim_amount * AIM_LINE_LEN, AIM_LINE_WIDTH));
            }
        }

        for e in self.enemies.iter().filter(|e| self.level.floor_of(e.pos.y) == cur) {
            let (rig, is_drone) = match e.kind {
                EnemyKind::Charger => (&m.charger, false),
                EnemyKind::Drone => (&m.drone, true),
            };
            let pin = PoseInput {
                t,
                moving: e.moving,
                windup: (e.state == ChargerState::Windup).then(|| stepped(1.0 - e.timer / CHARGER_WINDUP)),
                lunge: e.state == ChargerState::Recover && e.timer > CHARGER_RECOVER * 0.5,
                dash: false,
            };
            let pose = models::pose(rig.len(), is_drone, &pin);
            let root = Mat4::from_rotation_translation(face(e.facing), e.pos);
            for (part, w) in rig.iter().zip(models::rig_world(rig, root, &pose)) {
                out.push(flashed(part.mesh, w, e.hit_t));
            }
            shadow(&mut out, e.pos, enemy_radius(e.kind) * 1.2);
        }
        for s in self.shots.iter().filter(|s| self.level.floor_of(s.pos.y) == cur) {
            let mesh = if s.from_player { m.player_shot } else { m.enemy_shot };
            out.push(unlit(mesh, Mat4::from_translation(s.pos)));
            shadow(&mut out, s.pos, 0.15);
        }
        for b in &self.bombs {
            out.push(unlit(m.bomb, Mat4::from_translation(b.pos())));
            shadow(&mut out, b.pos(), 0.18);
        }
        for &(at, age) in &self.explosions {
            let r = BOMB_BLAST_RADIUS * (0.3 + 0.7 * age / EXPLOSION_SECS);
            out.push(unlit(m.explosion, Mat4::from_scale_rotation_translation(Vec3::splat(r), Quat::IDENTITY, at)));
        }
        for &(at, _, _, _) in &self.debris {
            out.push(lit(m.debris, Mat4::from_translation(at)));
        }
        for &(kind, at) in self.pickups.iter().filter(|(_, b)| self.level.floor_of(b.y) == cur) {
            let mesh = match kind {
                Pickup::Bolt => m.bolt,
                Pickup::Ammo(w) => m.ammo[w.index()],
            };
            out.push(unlit(mesh, Mat4::from_translation(at)));
            shadow(&mut out, at, 0.15);
        }
        out
    }
}



