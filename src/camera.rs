//! Orthographic iso camera: yaw steps with a short tween, follows its
//! target exactly, and snaps to the low-res texel grid.

use crate::tuning::*;
use glam::{Mat4, Vec2, Vec3, Vec4};

pub struct Camera {
    pub target: Vec3,
    yaw_from: f32,
    yaw_to: f32,
    tween: f32, // seconds since the last rotation started
}

pub struct Frame {
    pub view_proj: Mat4,
    /// Leftover sub-texel offset (0..1) the blit must apply, in texels.
    pub frac: Vec2,
}

impl Camera {
    pub fn new(target: Vec3) -> Camera {
        let y = CAMERA_YAW_DEG.to_radians();
        Camera { target, yaw_from: y, yaw_to: y, tween: ROTATE_TWEEN_SECS }
    }

    pub fn rotate(&mut self, steps: f32) {
        self.yaw_from = self.yaw();
        self.yaw_to += steps * std::f32::consts::FRAC_PI_2;
        self.tween = 0.0;
    }

    pub fn update(&mut self, dt: f32, target: Vec3) {
        self.tween = (self.tween + dt).min(ROTATE_TWEEN_SECS);
        self.target = target;
    }

    pub fn yaw(&self) -> f32 {
        let t = self.tween / ROTATE_TWEEN_SECS;
        self.yaw_from + (self.yaw_to - self.yaw_from) * t
    }

    /// (back, right, up): `back` points from the target toward the camera.
    fn basis(&self) -> (Vec3, Vec3, Vec3) {
        let (y, p) = (self.yaw(), CAMERA_PITCH_DEG.to_radians());
        let back = Vec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos());
        let right = Vec3::Y.cross(back).normalize();
        (back, right, back.cross(right))
    }

    /// Ground-plane (x, z) directions for screen right and screen up.
    pub fn ground_axes(&self) -> (Vec2, Vec2) {
        let y = self.yaw();
        (Vec2::new(y.cos(), -y.sin()), Vec2::new(-y.sin(), -y.cos()))
    }

    /// `size`: the low-res image size in texels.
    pub fn frame(&self, size: Vec2) -> Frame {
        let (back, right, up) = self.basis();
        let tx = self.target.dot(right) * TEXELS_PER_UNIT;
        let ty = self.target.dot(up) * TEXELS_PER_UNIT;
        let frac = Vec2::new(tx - tx.floor(), ty - ty.floor());
        let snapped = self.target - (right * frac.x + up * frac.y) / TEXELS_PER_UNIT;
        let eye = snapped + back * CAMERA_DISTANCE;
        let view = Mat4::from_cols(
            Vec4::new(right.x, up.x, back.x, 0.0),
            Vec4::new(right.y, up.y, back.y, 0.0),
            Vec4::new(right.z, up.z, back.z, 0.0),
            Vec4::new(-right.dot(eye), -up.dot(eye), -back.dot(eye), 1.0),
        );
        // orthographic, depth 0..1 from near to far
        let hw = (size.x + 2.0 * MARGIN as f32) / 2.0 / TEXELS_PER_UNIT;
        let hh = (size.y + 2.0 * MARGIN as f32) / 2.0 / TEXELS_PER_UNIT;
        let range = CAMERA_FAR - CAMERA_NEAR;
        let proj = Mat4::from_cols(
            Vec4::new(1.0 / hw, 0.0, 0.0, 0.0),
            Vec4::new(0.0, 1.0 / hh, 0.0, 0.0),
            Vec4::new(0.0, 0.0, -1.0 / range, 0.0),
            Vec4::new(0.0, 0.0, -CAMERA_NEAR / range, 1.0),
        );
        Frame { view_proj: proj * view, frac }
    }

    /// Ray through a point of the low-res image of `size` (pixels from
    /// top-left), using the unsnapped camera.
    pub fn ray(&self, px: Vec2, size: Vec2) -> (Vec3, Vec3) {
        let (back, right, up) = self.basis();
        let sx = (px.x - size.x / 2.0) / TEXELS_PER_UNIT;
        let sy = (size.y / 2.0 - px.y) / TEXELS_PER_UNIT;
        (self.target + back * CAMERA_DISTANCE + right * sx + up * sy, -back)
    }

    /// Where a low-res pixel's ray hits the horizontal plane at height `y`.
    pub fn pick(&self, px: Vec2, size: Vec2, y: f32) -> Vec3 {
        let (o, d) = self.ray(px, size);
        o + d * ((y - o.y) / d.y)
    }
}
