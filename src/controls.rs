//! Touch controls: a floating move stick on the left half of the screen,
//! a floating aim stick on the right half that fires while held at its
//! edge, and a few buttons. Positions are low-res pixels; `size` is the
//! low-res image size.

use crate::tuning::*;
use glam::Vec2;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Dash,
    Wrench,
    Weapons,
    RotateLeft,
    RotateRight,
}

/// Button, label and top-left corner.
pub fn buttons(size: Vec2) -> [(Button, &'static str, Vec2); 5] {
    [
        (Button::RotateLeft, "<", Vec2::new(size.x / 2.0 - BUTTON_SIZE - 3.0, 4.0)),
        (Button::RotateRight, ">", Vec2::new(size.x / 2.0 + 3.0, 4.0)),
        (Button::Weapons, "WPN", Vec2::new(size.x - BUTTON_SIZE - TOUCH_RIGHT_INSET, 18.0)),
        (Button::Wrench, "HIT", Vec2::new(size.x - BUTTON_SIZE - TOUCH_RIGHT_INSET, size.y - 2.0 * BUTTON_SIZE - 12.0)),
        (Button::Dash, "DASH", Vec2::new(size.x - BUTTON_SIZE - TOUCH_RIGHT_INSET, size.y - BUTTON_SIZE - 8.0)),
    ]
}

#[derive(Clone, Copy)]
enum Role {
    Move,
    Aim,
    Button,
}

#[derive(Clone, Copy)]
struct Touch {
    role: Role,
    origin: Vec2,
    pos: Vec2,
    order: u64,
}

#[derive(Default)]
pub struct Touches {
    touches: HashMap<u64, Touch>,
    count: u64,
    /// Set once any touch arrives; the on-screen controls are drawn from then on.
    pub seen: bool,
}

fn button_at(p: Vec2, size: Vec2) -> Option<Button> {
    buttons(size).iter().find(|(_, _, c)| p.cmpge(*c).all() && p.cmplt(*c + BUTTON_SIZE).all()).map(|b| b.0)
}

impl Touches {
    /// Returns the button pressed by a new touch, if any.
    pub fn start(&mut self, id: u64, p: Vec2, size: Vec2) -> Option<Button> {
        self.seen = true;
        let button = button_at(p, size);
        let role = match button {
            Some(_) => Role::Button,
            None if p.x < size.x / 2.0 => Role::Move,
            None => Role::Aim,
        };
        self.count += 1;
        self.touches.insert(id, Touch { role, origin: p, pos: p, order: self.count });
        button
    }

    pub fn moved(&mut self, id: u64, p: Vec2) {
        if let Some(t) = self.touches.get_mut(&id) {
            t.pos = p;
        }
    }

    pub fn end(&mut self, id: u64) {
        self.touches.remove(&id);
    }

    /// Stick offset clamped to the stick radius, in screen axes (y down).
    fn stick(&self, role: fn(Role) -> bool) -> Option<Vec2> {
        self.touches.values().find(|t| role(t.role)).map(|t| (t.pos - t.origin).clamp_length_max(STICK_RADIUS))
    }

    /// Movement of length 0..1, proportional to the thumb's distance from
    /// the stick origin (screen axes, y down).
    pub fn walk(&self) -> Vec2 {
        self.stick(|r| matches!(r, Role::Move)).map_or(Vec2::ZERO, |v| v / STICK_RADIUS)
    }

    /// Aim direction (screen axes, y down), how far the stick is pushed
    /// (0..1), and whether the thumb is at the edge.
    pub fn aim(&self) -> (Vec2, f32, bool) {
        self.stick(|r| matches!(r, Role::Aim)).map_or((Vec2::ZERO, 0.0, false), |v| {
            (v.normalize_or_zero(), v.length() / STICK_RADIUS, v.length() >= STICK_RADIUS - 0.01)
        })
    }

    /// Active sticks as (origin, knob) for drawing.
    pub fn sticks(&self) -> Vec<(Vec2, Vec2)> {
        self.touches
            .values()
            .filter(|t| !matches!(t.role, Role::Button))
            .map(|t| (t.origin, t.origin + (t.pos - t.origin).clamp_length_max(STICK_RADIUS)))
            .collect()
    }

    /// Position of the newest held touch (used to point at the weapon wheel).
    pub fn latest(&self) -> Option<Vec2> {
        self.touches.values().max_by_key(|t| t.order).map(|t| t.pos)
    }

    pub fn clear(&mut self) {
        self.touches.clear();
    }
}

/// Which wheel slot a pointer selects: slot i sits at angle i/n of a turn,
/// starting from the right and going clockwise on screen.
pub fn wheel_slot(pointer: Vec2, n: usize, size: Vec2) -> usize {
    let d = pointer - size / 2.0;
    let a = d.y.atan2(d.x).rem_euclid(std::f32::consts::TAU);
    (a / std::f32::consts::TAU * n as f32 + 0.5) as usize % n
}

pub fn wheel_slot_pos(i: usize, n: usize, size: Vec2) -> Vec2 {
    size / 2.0 + Vec2::from_angle(i as f32 / n as f32 * std::f32::consts::TAU) * WHEEL_RADIUS
}
