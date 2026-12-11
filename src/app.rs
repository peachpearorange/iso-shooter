//! Window, input (keyboard + mouse, or touch) and the frame loop.

use crate::controls::{self, Button, Touches};
use crate::game::{self, Game, WEAPONS};
use crate::tuning::*;
use crate::{camera, hud, level, models, render, station_gen};
use glam::{Mat4, UVec2, Vec2, Vec3, Vec3Swizzles};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

/// Where a location's level comes from.
enum Source {
    Generated(station_gen::Params),
    File(&'static str),
}

/// The places the shuttles link, in order: each one's shuttle flies to the
/// next, and the last one's back to the first. The game starts in the first.
const LOCATIONS: [Source; 3] = [
    Source::Generated(station_gen::Params { seed: 1, w: 64, h: 52, floors: 3 }),
    Source::Generated(station_gen::Params { seed: 7, w: 76, h: 44, floors: 2 }),
    Source::File(include_str!("../assets/station.ron")),
];

fn load(i: usize) -> level::Level {
    match &LOCATIONS[i] {
        Source::Generated(p) => level::Level::new(station_gen::station(p)),
        Source::File(text) => level::Level::parse(text),
    }
}

struct App {
    game: Game,
    /// The location being played, and the others as they were left.
    location: usize,
    parked: Vec<Option<(Game, models::Models)>>,
    camera: camera::Camera,
    hud: hud::Hud,
    store: models::MeshStore,
    models: models::Models,
    window: Option<Arc<Window>>,
    renderer: Option<render::Renderer>,
    last: Instant,
    keys: HashSet<KeyCode>,
    pressed: HashSet<KeyCode>, // since the last frame
    lmb: bool,
    cursor: Vec2, // window pixels
    touches: Touches,
    buttons: Vec<Button>, // touch buttons pressed since the last frame
    /// Weapon wheel: open while Some; the game is paused. Holds the
    /// highlighted slot. Opened by touch, it closes when a touch that
    /// started after it opened is released.
    wheel: Option<usize>,
    wheel_by_touch: bool,
    wheel_armed: bool,
    /// Shuttle flight between locations: seconds flown while Some.
    flight: Option<f32>,
}

pub fn run(event_loop: EventLoop<()>) {
    let level = load(0);
    let mut store = models::MeshStore::default();
    let models = models::build(&level, &mut store);
    let game = Game::new(level);
    let mut app = App {
        camera: camera::Camera::new(game.player.pos),
        game,
        location: 0,
        parked: LOCATIONS.iter().map(|_| None).collect(),
        hud: hud::Hud::new(),
        store,
        models,
        window: None,
        renderer: None,
        last: Instant::now(),
        keys: HashSet::new(),
        pressed: HashSet::new(),
        lmb: false,
        cursor: Vec2::ZERO,
        touches: Touches::default(),
        buttons: vec![],
        wheel: None,
        wheel_by_touch: false,
        wheel_armed: false,
        flight: None,
    };
    event_loop.run_app(&mut app).expect("run");
}

impl App {
    /// Low-res image size, its top-left in window pixels, and the scale.
    fn fit(&self) -> (UVec2, Vec2, f32) {
        let s = self.window.as_ref().map_or(Default::default(), |w| w.inner_size());
        render::fit(s.width.max(1), s.height.max(1))
    }

    /// Window pixels to low-res pixels.
    fn to_low(&self, p: Vec2) -> Vec2 {
        let (_, origin, scale) = self.fit();
        (p - origin) / scale
    }

    /// Fly to the next location, building it the first time.
    fn travel(&mut self) {
        let next = (self.location + 1) % LOCATIONS.len();
        let (mut game, models) = self.parked[next].take().unwrap_or_else(|| {
            let level = load(next);
            let models = models::build(&level, &mut self.store);
            (Game::new(level), models)
        });
        game.arrive(&self.game.player);
        self.game.travel = false;
        let left = (std::mem::replace(&mut self.game, game), std::mem::replace(&mut self.models, models));
        self.parked[self.location] = Some(left);
        self.location = next;
        if let Some(r) = &mut self.renderer {
            r.upload(&self.store);
        }
    }

    fn close_wheel(&mut self) {
        if let Some(i) = self.wheel.take() {
            self.game.select(WEAPONS[i]);
        }
    }

    fn frame(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(1.0 / 20.0);
        self.last = now;
        let pressed = std::mem::take(&mut self.pressed);
        let buttons = std::mem::take(&mut self.buttons);
        let tapped = |b| buttons.contains(&b);
        let (size, _, _) = self.fit();
        let sizef = size.as_vec2();

        if let Some(t) = &mut self.flight {
            *t += dt;
            if *t >= FLIGHT_SECS {
                self.flight = None;
                self.camera.update(dt, self.game.player.pos);
            }
        } else if (pressed.contains(&KeyCode::Tab) || tapped(Button::Weapons)) && self.wheel.is_none() {
            self.wheel = Some(self.game.player.weapon as usize);
            self.wheel_by_touch = tapped(Button::Weapons);
        }
        if self.wheel.is_some() {
            let pointer = if self.wheel_by_touch { self.touches.latest() } else { Some(self.to_low(self.cursor)) };
            if let Some(p) = pointer {
                self.wheel = Some(controls::wheel_slot(p, WEAPONS.len(), sizef));
            }
            if !self.wheel_by_touch && !self.keys.contains(&KeyCode::Tab) {
                self.close_wheel();
            }
        } else {
            if pressed.contains(&KeyCode::KeyQ) || tapped(Button::RotateLeft) {
                self.camera.rotate(-1.0);
            }
            if pressed.contains(&KeyCode::KeyE) || tapped(Button::RotateRight) {
                self.camera.rotate(1.0);
            }
            let (right, up) = self.camera.ground_axes();
            let screen_to_ground = |v: Vec2| right * v.x - up * v.y; // screen y points down
            let input = if self.touches.seen {
                let (aim, aim_amount, at_edge) = self.touches.aim();
                let aim = screen_to_ground(aim);
                let pos = self.game.player.pos;
                game::Input {
                    dir: screen_to_ground(self.touches.walk()),
                    aim,
                    aim_amount,
                    target: pos + glam::Vec3::new(aim.x, 0.0, aim.y) * BOMB_TOUCH_RANGE,
                    fire: at_edge,
                    dash: tapped(Button::Dash),
                }
            } else {
                let axis = |neg, pos| (self.keys.contains(&pos) as i32 - self.keys.contains(&neg) as i32) as f32;
                let keys = Vec2::new(axis(KeyCode::KeyA, KeyCode::KeyD), axis(KeyCode::KeyW, KeyCode::KeyS));
                let target = self.camera.pick(self.to_low(self.cursor), sizef, self.game.player.pos.y);
                game::Input {
                    dir: screen_to_ground(keys.normalize_or_zero()),
                    aim: (target - self.game.player.pos).xz(),
                    aim_amount: 1.0,
                    target,
                    fire: self.lmb,
                    dash: pressed.contains(&KeyCode::ShiftLeft) || pressed.contains(&KeyCode::ShiftRight),
                }
            };
            self.game.update(dt, &input);
            if self.game.travel {
                self.travel();
                self.flight = Some(0.0);
            }
            let target = if self.flight.is_some() { Vec3::ZERO } else { self.game.player.pos };
            self.camera.update(dt, target);
        }

        self.hud.draw(size, &self.game, self.wheel, &self.touches);
        let (draws, star_scroll) = match self.flight {
            // the shuttle alone in space, nose toward screen right, stars streaming past
            Some(t) => {
                let ahead = self.camera.ground_axes().0;
                let root = Mat4::from_translation(Vec3::Y * FLIGHT_BOB * (t * std::f32::consts::TAU).sin())
                    * Mat4::from_rotation_y((-ahead.x).atan2(-ahead.y));
                let draws = game::shuttle_parts(&self.models, root, 1.0)
                    .map(|(mesh, model)| game::Draw { mesh, model, depth: 0.0, unlit: false, flash: false });
                (Vec::from(draws), (t * FLIGHT_STAR_SPEED).floor())
            }
            None => (self.game.draws(&self.models), 0.0),
        };
        let window = self.window.as_ref().map(|w| w.inner_size());
        if let (Some(r), Some(s)) = (&mut self.renderer, window.filter(|s| s.width > 0 && s.height > 0)) {
            // keep the renderer at the size the HUD and camera were laid out for
            if r.size() != (s.width, s.height) {
                r.resize(s.width, s.height);
            }
            r.render(&self.camera.frame(sizef), &draws, &self.hud.pixels, star_scroll);
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let window = self.window.get_or_insert_with(|| {
            let attrs = Window::default_attributes()
                .with_title("iso-shooter")
                .with_inner_size(winit::dpi::PhysicalSize::new(LOW_W * WINDOW_SCALE, LOW_H * WINDOW_SCALE));
            Arc::new(el.create_window(attrs).expect("window"))
        });
        // the surface is lost while suspended (Android), so rebuild it here
        self.renderer = Some(render::Renderer::new(window.clone(), &self.store));
        self.last = Instant::now();
        window.request_redraw();
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.renderer = None;
        self.touches.clear();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(k) = event.physical_key {
                    match event.state {
                        ElementState::Pressed if !event.repeat => {
                            self.keys.insert(k);
                            self.pressed.insert(k);
                        }
                        ElementState::Released => {
                            self.keys.remove(&k);
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => self.cursor = Vec2::new(position.x as f32, position.y as f32),
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => self.lmb = state == ElementState::Pressed,
            WindowEvent::Touch(t) => {
                let p = self.to_low(Vec2::new(t.location.x as f32, t.location.y as f32));
                let size = self.fit().0.as_vec2();
                match t.phase {
                    TouchPhase::Started => {
                        if let Some(b) = self.touches.start(t.id, p, size) {
                            self.buttons.push(b);
                        }
                        self.wheel_armed |= self.wheel.is_some() && self.wheel_by_touch;
                    }
                    TouchPhase::Moved => self.touches.moved(t.id, p),
                    TouchPhase::Ended | TouchPhase::Cancelled => {
                        self.touches.end(t.id);
                        if std::mem::take(&mut self.wheel_armed) {
                            self.close_wheel();
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.frame();
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            _ => {}
        }
    }
}

