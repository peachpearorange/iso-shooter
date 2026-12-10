//! HUD drawn into a 480x270 RGBA image with a tiny pixel font.

use crate::palette as pal;
use crate::tuning::*;

pub struct Hud {
    pub pixels: Vec<u8>,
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
        'E' => [7, 4, 6, 4, 7],
        'L' => [4, 4, 4, 4, 7],
        'R' => [6, 5, 6, 5, 5],
        'S' => [7, 4, 7, 1, 7],
        'T' => [7, 2, 2, 2, 2],
        _ => [0; 5],
    }
}

impl Hud {
    pub fn new() -> Hud {
        Hud { pixels: vec![0; (LOW_W * LOW_H * 4) as usize] }
    }

    fn put(&mut self, x: i32, y: i32, c: [f32; 3]) {
        if x >= 0 && y >= 0 && (x as u32) < LOW_W && (y as u32) < LOW_H {
            let i = ((y as u32 * LOW_W + x as u32) * 4) as usize;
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

    fn text(&mut self, x: i32, y: i32, s: &str, c: [f32; 3]) {
        for (k, ch) in s.chars().enumerate() {
            for (row, bits) in glyph(ch).iter().enumerate() {
                for col in 0..3 {
                    if bits & (4 >> col) != 0 {
                        self.put(x + k as i32 * 4 + col, y + row as i32, c);
                    }
                }
            }
        }
    }

    pub fn draw(&mut self, health: i32, bolts: u32) {
        self.pixels.fill(0);
        for i in 0..PLAYER_MAX_HEALTH {
            self.rect(4 + i * 9, 4, 7, 7, pal::HUD_HEALTH, i < health);
        }
        self.text(4, 14, "BLASTER", pal::HUD_TEXT);
        let n = bolts.to_string();
        let x = LOW_W as i32 - 4 - n.len() as i32 * 4 + 1;
        self.text(x, 4, &n, pal::HUD_TEXT);
        self.rect(x - 8, 4, 5, 5, pal::BOLT, true);
    }
}
