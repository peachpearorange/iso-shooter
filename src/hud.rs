//! HUD drawn into an RGBA image the size of the low-res view, with a tiny pixel font.

use crate::controls::{self, Touches};
use crate::game::{Game, WEAPONS};
use crate::palette as pal;
use crate::tuning::*;
use glam::{UVec2, Vec2};

pub struct Hud {
    pub pixels: Vec<u8>,
    size: UVec2,
}

/// 3x5 glyphs, one row per 3-bit number (bit 2 = left column).
fn glyph(c: char) -> [u8; 5] {
    match c {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [7, 1, 7, 4, 7],
        '3' => [7, 1, 3, 1, 7],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 7, 1, 7],
        '6' => [7, 4, 7, 5, 7],
        '7' => [7, 1, 1, 2, 2],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 7],
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'C' => [3, 4, 4, 4, 3],
        'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7],
        'F' => [7, 4, 6, 4, 4],
        'G' => [3, 4, 5, 5, 3],
        'H' => [5, 5, 7, 5, 5],
        'I' => [7, 2, 2, 2, 7],
        'J' => [1, 1, 1, 5, 2],
        'K' => [5, 5, 6, 5, 5],
        'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 7, 5, 5],
        'N' => [6, 5, 5, 5, 5],
        'O' => [2, 5, 5, 5, 2],
        'P' => [6, 5, 6, 4, 4],
        'Q' => [2, 5, 5, 6, 3],
        'R' => [6, 5, 6, 5, 5],
        'S' => [3, 4, 2, 1, 6],
        'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7],
        'V' => [5, 5, 5, 5, 2],
        'W' => [5, 5, 7, 7, 5],
        'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2],
        'Z' => [7, 1, 2, 4, 7],
        '<' => [1, 2, 4, 2, 1],
        '>' => [4, 2, 1, 2, 4],
        _ => [0; 5],
    }
}

fn text_width(s: &str) -> i32 {
    s.len() as i32 * 4 - 1
}

impl Hud {
    pub fn new() -> Hud {
        Hud { pixels: vec![], size: UVec2::ZERO }
    }

    fn put(&mut self, x: i32, y: i32, c: [f32; 3]) {
        if x >= 0 && y >= 0 && (x as u32) < self.size.x && (y as u32) < self.size.y {
            let i = ((y as u32 * self.size.x + x as u32) * 4) as usize;
            self.pixels[i..i + 4].copy_from_slice(&[(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255]);
        }
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [f32; 3], filled: bool) {
        for j in 0..h {
            for i in 0..w {
                if filled || i == 0 || j == 0 || i == w - 1 || j == h - 1 {
                    self.put(x + i, y + j, c);
                }
            }
        }
    }

    fn circle(&mut self, c: Vec2, r: f32, col: [f32; 3]) {
        let steps = (r * 7.0) as i32;
        for k in 0..steps {
            let p = c + Vec2::from_angle(k as f32 / steps as f32 * std::f32::consts::TAU) * r;
            self.put(p.x as i32, p.y as i32, col);
        }
    }

    fn text(&mut self, x: i32, y: i32, s: &str, c: [f32; 3]) {
        self.text_scaled(x, y, s, c, 1);
    }

    /// Text with each font pixel drawn as an n x n block.
    fn text_scaled(&mut self, x: i32, y: i32, s: &str, c: [f32; 3], n: i32) {
        for (k, ch) in s.chars().enumerate() {
            for (row, bits) in glyph(ch).iter().enumerate() {
                for col in 0..3 {
                    if bits & (4 >> col) != 0 {
                        self.rect(x + (k as i32 * 4 + col) * n, y + row as i32 * n, n, n, c, true);
                    }
                }
            }
        }
    }

    /// `wheel`: the highlighted slot while the weapon wheel is open.
    pub fn draw(&mut self, size: UVec2, game: &Game, wheel: Option<usize>, touches: &Touches) {
        self.size = size;
        self.pixels.clear();
        self.pixels.resize((size.x * size.y * 4) as usize, 0);
        let sizef = size.as_vec2();
        let p = &game.player;
        for i in 0..PLAYER_MAX_HEALTH {
            self.rect(4 + i * 9, 4, 7, 7, pal::HUD_HEALTH, i < p.health);
        }
        let ammo = p.ammo[p.weapon as usize].to_string();
        let k = WEAPON_TEXT_SCALE;
        self.text_scaled(4, 14, p.weapon.name(), pal::HUD_TEXT, k);
        self.text_scaled(4 + (text_width(p.weapon.name()) + 4) * k, 14, &ammo, pal::HUD_TEXT, k);
        let n = p.bolts.to_string();
        let right = if touches.seen { TOUCH_RIGHT_INSET as i32 } else { 4 };
        let x = size.x as i32 - right - text_width(&n);
        self.text(x, 4, &n, pal::HUD_TEXT);
        self.rect(x - 8, 4, 5, 5, pal::BOLT, true);

        if touches.seen {
            for (_, label, at) in controls::buttons(sizef) {
                let s = BUTTON_SIZE as i32;
                self.rect(at.x as i32, at.y as i32, s, s, pal::HUD_TEXT, false);
                let n = BUTTON_TEXT_SCALE;
                self.text_scaled(at.x as i32 + (s - text_width(label) * n) / 2, at.y as i32 + (s - 5 * n) / 2, label, pal::HUD_TEXT, n);
            }
            for (origin, knob) in touches.sticks() {
                self.circle(origin, STICK_RADIUS, pal::HUD_TEXT);
                self.circle(knob, STICK_KNOB_RADIUS, pal::HUD_TEXT);
            }
        }

        if let Some(sel) = wheel {
            for (i, w) in WEAPONS.iter().enumerate() {
                let at = controls::wheel_slot_pos(i, WEAPONS.len(), sizef);
                let label = format!("{} {}", w.name(), p.ammo[i]);
                let col = if i == sel { pal::BOLT } else { pal::HUD_TEXT };
                self.text(at.x as i32 - text_width(&label) / 2, at.y as i32 - 2, &label, col);
            }
        }
    }
}
