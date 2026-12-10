mod camera;
mod game;
mod hud;
mod level;
mod mesh;
mod models;
mod palette;
mod props;
mod render;
mod tuning;

use glam::Vec2;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;
use tuning::*;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

struct Running {
    window: Arc<Window>,
    renderer: render::Renderer,
    models: models::Models,
    game: game::Game,
    camera: camera::Camera,
    hud: hud::Hud,
    last: Instant,
}

#[derive(Default)]
struct App {
    run: Option<Running>,
    keys: HashSet<KeyCode>,
    pressed: HashSet<KeyCode>, // since the last frame
    lmb: bool,
    rmb_pressed: bool,
    cursor: Vec2,
}

impl App {
    fn frame(&mut self) {
        let Some(r) = &mut self.run else { return };
        let now = Instant::now();
        let dt = (now - r.last).as_secs_f32().min(1.0 / 20.0);
        r.last = now;

        if self.pressed.contains(&KeyCode::KeyQ) {
            r.camera.rotate(-1.0);
        }
        if self.pressed.contains(&KeyCode::KeyE) {
            r.camera.rotate(1.0);
        }
        let axis = |neg, pos| (self.keys.contains(&pos) as i32 - self.keys.contains(&neg) as i32) as f32;
        let size = r.window.inner_size();
        let (origin, scale) = render::letterbox(size.width, size.height);
        let px = (self.cursor - origin) / scale;
        let input = game::Input {
            dir: Vec2::new(axis(KeyCode::KeyA, KeyCode::KeyD), axis(KeyCode::KeyS, KeyCode::KeyW)),
            aim: r.camera.pick(px, r.game.player.pos.y),
            fire: self.lmb,
            wrench: self.rmb_pressed,
            dash: self.pressed.contains(&KeyCode::ShiftLeft) || self.pressed.contains(&KeyCode::ShiftRight),
        };
        self.pressed.clear();
        self.rmb_pressed = false;

        r.game.update(dt, &input, r.camera.ground_axes());
        r.camera.update(dt, r.game.player.pos);
        r.hud.draw(r.game.player.health, r.game.player.bolts);
        let draws = r.game.draws(&r.models);
        r.renderer.render(&r.camera.frame(), &draws, &r.hud.pixels);
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.run.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("iso-shooter")
            .with_inner_size(winit::dpi::PhysicalSize::new(LOW_W * WINDOW_SCALE, LOW_H * WINDOW_SCALE));
        let window = Arc::new(el.create_window(attrs).expect("window"));
        let level = level::Level::load(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/station.ron"));
        let mut store = models::MeshStore::default();
        let models = models::build(&level, &mut store);
        let renderer = render::Renderer::new(window.clone(), &store);
        let game = game::Game::new(level);
        let camera = camera::Camera::new(game.player.pos);
        self.run = Some(Running { window, renderer, models, game, camera, hud: hud::Hud::new(), last: Instant::now() });
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => {
                if let Some(r) = &mut self.run {
                    r.renderer.resize(s.width, s.height);
                }
            }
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
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                match button {
                    MouseButton::Left => self.lmb = down,
                    MouseButton::Right if down => self.rmb_pressed = true,
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested => {
                self.frame();
                if let Some(r) = &self.run {
                    r.window.request_redraw();
                }
            }
            _ => {}
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.run_app(&mut App::default()).expect("run");
}
