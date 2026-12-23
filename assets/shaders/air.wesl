// Additive "air": steam over the mug, dust in the lamp beam. Premultiplied, drawn after the jelly.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::globals};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> a: vec4<f32>; // kind, strength, aspect
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var ns: sampler;
fn n(p: vec2<f32>) -> f32 { return textureSampleLevel(noise, ns, p, 0.0).r; }
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv; let t = globals.time;
    if a.x < 0.5 { // steam
        let h = 1.0 - uv.y;
        let bend = (n(vec2(0.13, h * 0.012 - t * 0.0011)) - 0.5) * 1.1 * h;
        let x = (uv.x - 0.5 + bend) / (0.16 + 0.42 * h);
        let w = n(vec2(uv.x * 0.018 + bend * 0.02, h * 0.011 - t * 0.0016)) * n(vec2(uv.x * 0.031 + 0.4, h * 0.017 - t * 0.0027));
        let s = smoothstep(0.16, 0.52, w) * exp(-x * x * 3.0) * smoothstep(0.0, 0.10, h) * (1.0 - smoothstep(0.45, 1.0, h));
        return vec4(vec3(1.0, 0.80, 0.62) * s * 0.55 * a.y, 0.0);
    }
    var c = 0.0; // dust: two drifting layers of soft motes, brighter inside the beam
    let q = vec2(uv.x * a.z, uv.y);
    let beam = exp(-pow((q.x - 0.30 - q.y * 0.62) / 0.42, 2.0));
    for (var l = 0; l < 2; l++) {
        let f = 6.0 + f32(l) * 5.0; let p = q * f + vec2(t * 0.045, -t * 0.03) * (1.0 + f32(l)) + f32(l) * 7.3;
        let i = floor(p); let r = textureLoad(noise, vec2<i32>(i) & vec2(255), 0); let k = textureLoad(noise, vec2<i32>(i + 57.0) & vec2(255), 0).r;
        let o = vec2(0.5) + 0.32 * vec2(sin(t * 0.4 + r.r * 40.0), cos(t * 0.33 + k * 40.0));
        let d = length(fract(p) - o); let rad = 0.030 + 0.05 * k;
        c += smoothstep(rad, 0.0, d) * step(0.70, r.r) * (0.35 + 0.65 * sin(t * 0.8 + k * 30.0) * sin(t * 0.8 + k * 30.0));
    }
    let calm = mix(0.18, 1.0, smoothstep(0.30, 0.62, length((uv - vec2(0.5, 0.48)) * vec2(1.35, 1.0)))); // keep the board clean
    c *= calm;
    return vec4(vec3(1.0, 0.66, 0.36) * (c * (0.10 + 0.55 * beam) + beam * 0.012) * a.y, 0.0);
}
