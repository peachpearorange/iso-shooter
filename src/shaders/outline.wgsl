// 1-texel outlines from depth and normal edges, at low res.

struct Params {
    depth: vec4<f32>, // near, far, depth threshold, normal threshold
    color: vec4<f32>,
};

@group(0) @binding(0) var color_tex: texture_2d<f32>;
@group(0) @binding(1) var normal_tex: texture_2d<f32>;
@group(0) @binding(2) var depth_tex: texture_depth_2d;
@group(0) @binding(3) var<uniform> p: Params;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn depth_at(c: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(depth_tex));
    let d = textureLoad(depth_tex, clamp(c, vec2<i32>(0), size - 1), 0);
    return p.depth.x + d * (p.depth.y - p.depth.x);
}

fn normal_at(c: vec2<i32>) -> vec3<f32> {
    let size = vec2<i32>(textureDimensions(normal_tex));
    return textureLoad(normal_tex, clamp(c, vec2<i32>(0), size - 1), 0).xyz * 2.0 - 1.0;
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = vec2<i32>(pos.xy);
    let d = depth_at(c);
    let n = normal_at(c);
    var edge = false;
    // silhouettes: mark the nearer texel only, so lines stay 1 texel wide
    for (var k = 0; k < 4; k++) {
        let off = array<vec2<i32>, 4>(vec2(1, 0), vec2(-1, 0), vec2(0, 1), vec2(0, -1))[k];
        if (depth_at(c + off) - d > p.depth.z) {
            edge = true;
        }
    }
    // creases: compare right and down neighbours on the same surface depth
    for (var k = 0; k < 2; k++) {
        let off = array<vec2<i32>, 2>(vec2(1, 0), vec2(0, 1))[k];
        if (abs(depth_at(c + off) - d) <= p.depth.z && dot(n, normal_at(c + off)) < p.depth.w) {
            edge = true;
        }
    }
    if (edge) {
        return vec4<f32>(p.color.rgb, 1.0);
    }
    return textureLoad(color_tex, c, 0);
}
