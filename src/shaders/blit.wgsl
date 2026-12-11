// Whole-number nearest-neighbour upscale with letterboxing. The low-res
// image is shifted by the camera's leftover sub-texel offset.

struct Params {
    origin: vec2<f32>,
    scale: f32,
    to_linear: f32,
    frac: vec2<f32>,
    size: vec2<f32>, // low-res image size
    space: vec4<f32>, // rgb, star scroll in texels
    star: vec4<f32>, // rgb, density
};

@group(0) @binding(0) var low_tex: texture_2d<f32>;
@group(0) @binding(1) var hud_tex: texture_2d<f32>;
@group(0) @binding(2) var<uniform> p: Params;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let local = (pos.xy - p.origin) / p.scale;
    if (any(local < vec2<f32>(0.0)) || any(local >= p.size)) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let src = vec2<i32>(floor(local + vec2<f32>(1.0 + p.frac.x, 1.0 - p.frac.y)));
    let low = textureLoad(low_tex, src, 0);
    var c = low.rgb;
    if (low.a < 0.5) {
        // space: stars fixed to the screen, so they never crawl;
        // space.w scrolls them left whole texels during shuttle flight
        let cell = floor(local) + vec2<f32>(p.space.w, 0.0);
        let h = fract(sin(dot(cell, vec2<f32>(12.9898, 78.233))) * 43758.5453);
        c = select(p.space.rgb, p.star.rgb * (0.5 + 0.5 * fract(h * 97.0)), h < p.star.w);
    }
    let h = textureLoad(hud_tex, vec2<i32>(floor(local)), 0);
    c = mix(c, h.rgb, h.a);
    if (p.to_linear > 0.5) {
        c = pow(c, vec3<f32>(2.2));
    }
    return vec4<f32>(c, 1.0);
}
