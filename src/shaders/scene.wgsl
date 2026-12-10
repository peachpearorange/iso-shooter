struct Globals {
    view_proj: mat4x4<f32>,
    light_dir: vec4<f32>, // xyz: direction the light travels
    light: vec4<f32>,     // band threshold 0, band threshold 1, ambient
    levels: vec4<f32>,    // brightness of bands 0, 1, 2
    tint: vec4<f32>,      // darken and desaturate per floor of depth
};

struct DrawData {
    model: mat4x4<f32>,
    params: vec4<f32>, // x: floors below current, y: unlit
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var<storage, read> draws: array<DrawData>;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) ao: f32,
    @location(3) @interpolate(flat) params: vec4<f32>,
};

@vertex
fn vs(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) ao: f32,
    @builtin(instance_index) draw: u32,
) -> VsOut {
    let d = draws[draw];
    var o: VsOut;
    o.pos = g.view_proj * d.model * vec4<f32>(pos, 1.0);
    o.normal = (d.model * vec4<f32>(normal, 0.0)).xyz;
    o.color = color;
    o.ao = ao;
    o.params = d.params;
    return o;
}

struct FsOut {
    @location(0) color: vec4<f32>,
    @location(1) normal: vec4<f32>,
};

@fragment
fn fs(i: VsOut) -> FsOut {
    let n = normalize(i.normal);
    var c = i.color;
    if (i.params.y < 0.5) {
        let ambient = g.light.z;
        let v = (ambient + (1.0 - ambient) * max(dot(n, -g.light_dir.xyz), 0.0)) * i.ao;
        var level = g.levels.x;
        if (v >= g.light.y) {
            level = g.levels.z;
        } else if (v >= g.light.x) {
            level = g.levels.y;
        }
        c = c * level;
        let depth = i.params.x;
        let grey = vec3<f32>(dot(c, vec3<f32>(0.299, 0.587, 0.114)));
        c = mix(c, grey, min(g.tint.y * depth, 1.0)) * max(1.0 - g.tint.x * depth, 0.0);
    }
    var o: FsOut;
    o.color = vec4<f32>(c, 1.0);
    o.normal = vec4<f32>(n * 0.5 + 0.5, 1.0);
    return o;
}
