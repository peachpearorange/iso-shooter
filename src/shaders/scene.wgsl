struct Globals {
    view_proj: mat4x4<f32>,
    light_dir: vec4<f32>, // xyz: direction the light travels
    light: vec4<f32>,     // band threshold 0, band threshold 1, ambient
    levels: vec4<f32>,    // brightness of bands 0, 1, 2
    tint: vec4<f32>,      // darken and desaturate per floor of depth
};

@group(0) @binding(0) var<uniform> g: Globals;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) ao: f32,
    @location(3) world: vec3<f32>,
    @location(4) @interpolate(flat) params: vec4<f32>,
    @location(5) @interpolate(flat) pattern: u32,
};

@vertex
fn vs(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) ao: f32,
    @location(4) pattern: u32,
    // per draw: model matrix columns, then x = floors below current, y = unlit, z = hit flash (white)
    @location(5) m0: vec4<f32>,
    @location(6) m1: vec4<f32>,
    @location(7) m2: vec4<f32>,
    @location(8) m3: vec4<f32>,
    @location(9) params: vec4<f32>,
) -> VsOut {
    let model = mat4x4<f32>(m0, m1, m2, m3);
    let world = model * vec4<f32>(pos, 1.0);
    var o: VsOut;
    o.pos = g.view_proj * world;
    o.normal = (model * vec4<f32>(normal, 0.0)).xyz;
    o.color = color;
    o.ao = ao;
    o.world = world.xyz;
    o.params = params;
    o.pattern = pattern;
    return o;
}

// ---- surface patterns: texture emerges from material + world position ----
// One low-res texel is 1/TEXELS_PER_UNIT (about 0.036) world units; features are kept at least 0.05.

fn hash3(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash3(i), hash3(i + vec3(1.0, 0.0, 0.0)), u.x), mix(hash3(i + vec3(0.0, 1.0, 0.0)), hash3(i + vec3(1.0, 1.0, 0.0)), u.x), u.y);
    let b = mix(mix(hash3(i + vec3(0.0, 0.0, 1.0)), hash3(i + vec3(1.0, 0.0, 1.0)), u.x), mix(hash3(i + vec3(0.0, 1.0, 1.0)), hash3(i + vec3(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(a, b, u.z);
}

// -1, 0 or +1: noise thresholded into rare dark and light blotches
fn blotch(v: f32) -> f32 {
    return f32(v > 0.68) - f32(v < 0.32);
}

const PAINT: u32 = 1u;
const PANEL: u32 = 2u;
const METAL: u32 = 3u;
const DECK: u32 = 4u;
const WOOD: u32 = 5u;
const SCREEN: u32 = 6u;
const SPACE: u32 = 7u;

fn pattern(kind: u32, p: vec3<f32>, n: vec3<f32>) -> f32 {
    // face coordinates: (along, across) on the surface
    var along = p.x;
    var across = p.z;
    if (abs(n.y) < 0.5) {
        along = dot(p.xz, normalize(vec2<f32>(-n.z, n.x)));
        across = p.y;
    }
    var m = 1.0;
    if (kind == PAINT || kind == PANEL) {
        m = 1.0 + 0.06 * blotch(noise(p * 3.0));
        if (kind == PANEL && fract(along) < 0.05) {
            m *= 0.82; // seam between wall panels
        }
    } else if (kind == METAL) {
        m = 1.0 + 0.07 * blotch(noise(vec3<f32>(along * 2.0, across * 16.0, 0.0)));
    } else if (kind == DECK) {
        let cell = floor(vec2<f32>(along, across));
        let l = fract(vec2<f32>(along, across));
        m = 1.0 + 0.1 * (hash3(vec3<f32>(cell, 3.0)) - 0.5) + 0.05 * blotch(noise(p * 8.0));
        if (min(l.x, l.y) < 0.05) {
            m *= 0.8; // plate seam
        }
        let r = abs(l - 0.5);
        if (length(r - vec2<f32>(0.38)) < 0.045) {
            m *= 1.18; // rivets near the plate corners
        }
    } else if (kind == WOOD) {
        let plank = floor(across / 0.2);
        let board = floor(along / 1.3 + hash3(vec3<f32>(plank, 1.0, 1.0)));
        m = 1.0 + 0.16 * (hash3(vec3<f32>(plank, board, 5.0)) - 0.5);
        m *= 1.0 + 0.08 * blotch(noise(vec3<f32>(along * 3.0, across * 30.0, plank)));
        if (fract(across / 0.2) < 0.25) {
            m *= 0.72; // gap between planks
        }
    } else if (kind == SCREEN) {
        if (fract(across / 0.1) < 0.5) {
            m = 0.7; // scanlines
        }
    }
    return m;
}

@fragment
fn fs(i: VsOut) -> @location(0) vec4<f32> {
    if (i.pattern == SPACE) {
        return vec4<f32>(0.0); // alpha 0: the upscale pass draws the starfield here
    }
    let n = normalize(i.normal);
    var c = i.color * pattern(i.pattern, i.world, n);
    if (i.params.y < 0.5 && i.pattern != SCREEN) {
        let ambient = g.light.z;
        let v = ambient + (1.0 - ambient) * max(dot(n, -g.light_dir.xyz), 0.0);
        var level = g.levels.x;
        if (v >= g.light.y) {
            level = g.levels.z;
        } else if (v >= g.light.x) {
            level = g.levels.y;
        }
        c = c * level * i.ao;
        let depth = i.params.x;
        let grey = vec3<f32>(dot(c, vec3<f32>(0.299, 0.587, 0.114)));
        c = mix(c, grey, min(g.tint.y * depth, 1.0)) * max(1.0 - g.tint.x * depth, 0.0);
    }
    c = mix(c, vec3<f32>(1.0), i.params.z);
    return vec4<f32>(c, 1.0);
}
