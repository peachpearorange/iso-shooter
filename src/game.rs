//! Game state and simulation for one station.

use crate::level::{collide, floor_y, spot_pos, EnemyKind, Level, Tile};
use crate::models::{self, MeshId, Models, PoseInput};
use crate::tuning::*;
use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};

#[derive(Default)]
pub struct Input {
    pub dir: Vec2, // x = screen right, y = screen up
    pub aim: Vec3, // aim point on the player's floor plane
    pub fire: bool,
    pub wrench: bool,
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
    dash_t: f32,
    dash_cd: f32,
    dash_dir: Vec2,
    fire_cd: f32,
    swing: Option<f32>,
    elevator_armed: bool,
    checkpoint: Vec3,
}

#[derive(PartialEq, Clone, Copy)]
enum ChargerState {
    Chase,
    Windup,
    Recover,
}

pub struct Enemy {
    kind: EnemyKind,
    pos: Vec3,
    facing: Vec2,
    moving: bool,
    health: i32,
    state: ChargerState,
    timer: f32,
    arena: usize,
}

struct Shot {
    pos: Vec3,
    vel: Vec2,
    from_player: bool,
    range: f32,
}

struct ArenaState {
    started: bool,
    cleared: bool,
    wave: usize,
}

pub struct Game {
    pub level: Level,
    pub player: Player,
    enemies: Vec<Enemy>,
    shots: Vec<Shot>,
    bolts: Vec<Vec3>,
    arenas: Vec<ArenaState>,
    pub time: f32,
}

pub struct Draw {
    pub mesh: MeshId,
    pub model: Mat4,
    pub depth: f32, // floors below the current one
    pub unlit: bool,
}

fn face(dir: Vec2) -> Quat {
    Quat::from_rotation_y(dir.x.atan2(dir.y))
}

fn stepped(t: f32) -> f32 {
    (t * ANIM_FPS).floor() / ANIM_FPS
}

impl Game {
    pub fn new(level: Level) -> Game {
        let start = spot_pos(&level.file.player_start);
        let arenas = level.file.arenas.iter().map(|_| ArenaState { started: false, cleared: false, wave: 0 }).collect();
        Game {
            player: Player {
                pos: start,
                vel_y: 0.0,
                airborne: false,
                facing: Vec2::Y,
                moving: false,
                health: PLAYER_MAX_HEALTH,
                bolts: 0,
                dash_t: 0.0,
                dash_cd: 0.0,
                dash_dir: Vec2::Y,
                fire_cd: 0.0,
                swing: None,
                elevator_armed: false,
                checkpoint: start,
            },
            level,
            enemies: vec![],
            shots: vec![],
            bolts: vec![],
            arenas,
            time: 0.0,
        }
    }

    pub fn current_floor(&self) -> usize {
        self.level.floor_of(self.player.pos.y)
    }

    fn door_locked(&self, floor: usize, x: i32, z: i32) -> bool {
        self.level.file.arenas.iter().zip(&self.arenas).any(|(a, s)| {
            a.floor == floor && s.started && !s.cleared && a.doors.contains(&(x, z))
        })
    }

    fn blocks_player(&self, floor: usize, x: i32, z: i32) -> bool {
        self.level.tile(floor, x, z) == Tile::Wall || self.door_locked(floor, x, z)
    }

    fn blocks_enemy(&self, floor: usize, x: i32, z: i32) -> bool {
        self.blocks_player(floor, x, z) || self.level.tile(floor, x, z) == Tile::Void
    }

    pub fn update(&mut self, dt: f32, input: &Input, ground_axes: (Vec2, Vec2)) {
        self.time += dt;
        self.update_player(dt, input, ground_axes);
        self.update_arenas();
        self.update_enemies(dt);
        self.update_shots(dt);
        self.update_bolts(dt);
        if self.player.health <= 0 || self.player.pos.y < -FALL_RESPAWN_DEPTH {
            self.respawn();
        }
    }

    fn update_player(&mut self, dt: f32, input: &Input, (right, up): (Vec2, Vec2)) {
        let floor = self.current_floor();
        let p = &mut self.player;
        p.dash_cd -= dt;
        p.fire_cd -= dt;
        p.dash_t -= dt;
        p.swing = p.swing.map(|s| s + dt / WRENCH_COOLDOWN).filter(|&s| s < 1.0);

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

        let dir = right * input.dir.x + up * input.dir.y;
        let dir = dir.normalize_or_zero();
        p.moving = dir != Vec2::ZERO;
        if input.dash && p.dash_cd <= 0.0 {
            p.dash_t = DASH_SECS;
            p.dash_cd = DASH_COOLDOWN;
            p.dash_dir = if p.moving { dir } else { p.facing };
        }
        let vel = if p.dash_t > 0.0 { p.dash_dir * DASH_SPEED } else { dir * PLAYER_SPEED };
        let xz = p.pos.xz() + vel * dt;
        let xz = collide(xz, PLAYER_RADIUS, |x, z| self.blocks_player(floor, x, z));
        let p = &mut self.player;
        p.pos = Vec3::new(xz.x, p.pos.y, xz.y);
        if self.level.ground_below(xz, p.pos.y).is_none_or(|g| g < p.pos.y - 0.01) {
            p.airborne = true;
            p.dash_t = 0.0;
        }

        let aim = (input.aim.xz() - p.pos.xz()).normalize_or_zero();
        if aim != Vec2::ZERO {
            p.facing = aim;
        }
        if input.fire && p.fire_cd <= 0.0 {
            p.fire_cd = BLASTER_INTERVAL;
            let origin = p.pos.xz() + p.facing * 0.4;
            self.shots.push(Shot {
                pos: Vec3::new(origin.x, p.pos.y + BLASTER_HEIGHT, origin.y),
                vel: p.facing * BLASTER_SPEED,
                from_player: true,
                range: BLASTER_RANGE,
            });
        }
        if input.wrench && p.swing.is_none() {
            p.swing = Some(0.0);
            let (pp, facing) = (p.pos, p.facing);
            let cos_half = (WRENCH_ARC_DEG.to_radians() / 2.0).cos();
            for e in self.enemies.iter_mut().filter(|e| (e.pos.y - pp.y).abs() < 2.0) {
                let d = e.pos.xz() - pp.xz();
                if d.length() < WRENCH_RANGE + enemy_radius(e.kind) && d.normalize_or_zero().dot(facing) >= cos_half {
                    e.health -= WRENCH_DAMAGE;
                }
            }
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
        if let Some(c) = self.level.file.checkpoints.iter().find(|c| on(c)) {
            p.checkpoint = spot_pos(c);
        }
    }

    fn update_arenas(&mut self) {
        let floor = self.current_floor();
        let pp = self.player.pos;
        for (i, a) in self.level.file.arenas.iter().enumerate() {
            let s = &mut self.arenas[i];
            let (x0, z0, x1, z1) = a.zone;
            let inside = a.floor == floor && !self.player.airborne && pp.x > x0 && pp.x < x1 && pp.z > z0 && pp.z < z1;
            if !s.started && inside {
                s.started = true;
                s.wave = 0;
            } else if s.started && !s.cleared && !self.enemies.iter().any(|e| e.arena == i) {
                s.wave += 1;
            } else {
                continue;
            }
            match a.waves.get(s.wave) {
                Some(wave) => self.enemies.extend(wave.iter().map(|sp| Enemy {
                    kind: sp.kind,
                    pos: Vec3::new(sp.x, floor_y(a.floor), sp.z),
                    facing: Vec2::Y,
                    moving: false,
                    health: if sp.kind == EnemyKind::Charger { CHARGER_HEALTH } else { DRONE_HEALTH },
                    state: ChargerState::Chase,
                    timer: DRONE_FIRE_INTERVAL,
                    arena: i,
                })),
                None => s.cleared = true,
            }
        }
    }

    fn update_enemies(&mut self, dt: f32) {
        let floor = self.current_floor();
        let pp = self.player.pos;
        let invulnerable = self.player.dash_t > 0.0;
        let mut damage = 0;
        let mut moved = vec![];
        for (i, e) in self.enemies.iter_mut().enumerate() {
            e.moving = false;
            let to = pp.xz() - e.pos.xz();
            let dist = to.length();
            let ef = self.level.floor_of(e.pos.y);
            if ef != floor || self.player.airborne || dist > PERCEIVE_RADIUS {
                continue;
            }
            let dir = to / dist.max(1e-4);
            e.facing = dir;
            e.timer -= dt;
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
        self.player.health -= damage;
    }

    fn update_shots(&mut self, dt: f32) {
        let floor = self.current_floor();
        let pp = self.player.pos;
        let invulnerable = self.player.dash_t > 0.0 || self.player.airborne;
        let mut player_hits = 0;
        let mut shots = std::mem::take(&mut self.shots);
        shots.retain_mut(|s| {
            let step = s.vel * dt;
            s.pos += Vec3::new(step.x, 0.0, step.y);
            s.range -= step.length();
            let sf = self.level.floor_of(s.pos.y);
            if s.range <= 0.0 || self.blocks_player(sf, s.pos.x.floor() as i32, s.pos.z.floor() as i32) {
                return false;
            }
            if s.from_player {
                if let Some(e) = self.enemies.iter_mut().find(|e| {
                    self.level.floor_of(e.pos.y) == sf
                        && e.pos.xz().distance(s.pos.xz()) < enemy_radius(e.kind) + PROJECTILE_RADIUS
                }) {
                    e.health -= BLASTER_DAMAGE;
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
        self.player.health -= player_hits;

        // dead enemies drop bolts
        for e in self.enemies.iter().filter(|e| e.health <= 0) {
            for k in 0..BOLTS_PER_ENEMY {
                let a = k as f32 / BOLTS_PER_ENEMY as f32 * std::f32::consts::TAU;
                let p = e.pos.xz() + Vec2::from_angle(a) * BOLT_SCATTER;
                self.bolts.push(Vec3::new(p.x, floor_y(self.level.floor_of(e.pos.y)) + BOLT_HEIGHT, p.y));
            }
        }
        self.enemies.retain(|e| e.health > 0);
    }

    fn update_bolts(&mut self, dt: f32) {
        let pp = self.player.pos;
        let floor = self.current_floor();
        let before = self.bolts.len();
        let level = &self.level;
        self.bolts.retain_mut(|b| {
            if level.floor_of(b.y) != floor {
                return true;
            }
            let to = pp.xz() - b.xz();
            let d = to.length();
            if d < BOLT_COLLECT_RADIUS {
                return false;
            }
            if d < BOLT_MAGNET_RADIUS {
                let s = to / d * (BOLT_MAGNET_SPEED * dt).min(d);
                *b += Vec3::new(s.x, 0.0, s.y);
            }
            true
        });
        self.player.bolts += (before - self.bolts.len()) as u32;
    }

    fn respawn(&mut self) {
        let p = &mut self.player;
        p.pos = p.checkpoint;
        p.health = PLAYER_MAX_HEALTH;
        p.airborne = false;
        p.vel_y = 0.0;
        p.elevator_armed = false;
        self.shots.clear();
        // an unfinished arena resets so it can be retried
        for (i, s) in self.arenas.iter_mut().enumerate() {
            if s.started && !s.cleared {
                s.started = false;
                self.enemies.retain(|e| e.arena != i);
            }
        }
    }

    pub fn draws(&self, m: &Models) -> Vec<Draw> {
        let cur = self.current_floor();
        let mut out = vec![];
        for (f, &mesh) in m.floors.iter().enumerate().take(cur + 1) {
            out.push(Draw { mesh, model: Mat4::IDENTITY, depth: (cur - f) as f32, unlit: false });
        }
        let lit = |mesh, model| Draw { mesh, model, depth: 0.0, unlit: false };
        let unlit = |mesh, model| Draw { mesh, model, depth: 0.0, unlit: true };
        for (a, s) in self.level.file.arenas.iter().zip(&self.arenas) {
            if a.floor == cur && s.started && !s.cleared {
                for &(x, z) in &a.doors {
                    out.push(lit(m.door, Mat4::from_translation(Vec3::new(x as f32, floor_y(cur), z as f32))));
                }
            }
        }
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
            swing: p.swing.map(stepped),
            windup: None,
            lunge: false,
            dash: p.dash_t > 0.0,
        };
        let mut pose = models::pose(m.player.len(), false, &pin);
        models::player_arms(&pin, &mut pose);
        let root = Mat4::from_rotation_translation(face(p.facing), p.pos);
        for (part, w) in m.player.iter().zip(models::rig_world(&m.player, root, &pose)) {
            out.push(lit(part.mesh, w));
        }
        shadow(&mut out, p.pos, PLAYER_RADIUS * 1.2);

        for e in self.enemies.iter().filter(|e| self.level.floor_of(e.pos.y) == cur) {
            let (rig, is_drone) = match e.kind {
                EnemyKind::Charger => (&m.charger, false),
                EnemyKind::Drone => (&m.drone, true),
            };
            let pin = PoseInput {
                t,
                moving: e.moving,
                swing: None,
                windup: (e.state == ChargerState::Windup).then(|| stepped(1.0 - e.timer / CHARGER_WINDUP)),
                lunge: e.state == ChargerState::Recover && e.timer > CHARGER_RECOVER * 0.5,
                dash: false,
            };
            let pose = models::pose(rig.len(), is_drone, &pin);
            let root = Mat4::from_rotation_translation(face(e.facing), e.pos);
            for (part, w) in rig.iter().zip(models::rig_world(rig, root, &pose)) {
                out.push(lit(part.mesh, w));
            }
            shadow(&mut out, e.pos, enemy_radius(e.kind) * 1.2);
        }
        for s in self.shots.iter().filter(|s| self.level.floor_of(s.pos.y) == cur) {
            let mesh = if s.from_player { m.player_shot } else { m.enemy_shot };
            out.push(unlit(mesh, Mat4::from_translation(s.pos)));
            shadow(&mut out, s.pos, 0.15);
        }
        for &b in self.bolts.iter().filter(|b| self.level.floor_of(b.y) == cur) {
            out.push(unlit(m.bolt, Mat4::from_translation(b)));
            shadow(&mut out, b, 0.15);
        }
        out
    }
}

fn enemy_radius(k: EnemyKind) -> f32 {
    match k {
        EnemyKind::Charger => CHARGER_RADIUS,
        EnemyKind::Drone => DRONE_RADIUS,
    }
}
