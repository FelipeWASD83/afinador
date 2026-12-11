// The benchmark scene. One pipeline, two uses:
//  - GPU part: a full-screen ray march through a repeated field of wobbling spheres, a fixed number of steps per
//    pixel (no early exit, so every run does exactly the same work), drawn a few times per frame with blending.
//  - CPU part: thousands of tiny triangles, each with its own uniform block (dynamic offset), iters = 0.

struct Params {
    color: vec4<f32>,
    offset: vec2<f32>,
    scale: f32,
    iters: u32,
};

@group(0) @binding(0) var<uniform> p: Params;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VOut {
    var xy = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    let v = xy[i];
    var o: VOut;
    o.pos = vec4<f32>(v * p.scale + p.offset, 0.0, 1.0);
    o.uv = v * 0.5 + vec2<f32>(0.5, 0.5);
    return o;
}

@fragment
fn fs(in: VOut) -> @location(0) vec4<f32> {
    if (p.iters == 0u) {
        return p.color;
    }
    let t0 = p.color.w;
    let ro = vec3<f32>(sin(t0) * 0.5, cos(t0 * 0.7) * 0.5, t0);
    let rd = normalize(vec3<f32>(in.uv * 2.0 - vec2<f32>(1.0, 1.0), 1.4));
    var t = 0.0;
    var glow = 0.0;
    for (var k = 0u; k < p.iters; k = k + 1u) {
        let pos = ro + rd * t;
        let q = fract(pos * 0.5 + vec3<f32>(0.5, 0.5, 0.5)) * 2.0 - vec3<f32>(1.0, 1.0, 1.0);
        let wobble = 0.06 * sin(pos.x * 7.0 + t0) * sin(pos.y * 5.0) * sin(pos.z * 3.0);
        let d = length(q) - 0.33 + wobble;
        glow = glow + 0.015 / (0.04 + abs(d));
        t = t + max(abs(d) * 0.55, 0.012);
    }
    let c = p.color.rgb * glow * 0.03;
    return vec4<f32>(c / (vec3<f32>(1.0, 1.0, 1.0) + c), 0.35);
}
