// Additive "air": steam over the mug, dust in the lamp beam, rays of the sun and the moon. Premultiplied, drawn after the jelly.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::{globals, view}};
import super::heaven::{on_arc, sky_way};
@if(DEPTH_PREPASS)
import bevy_pbr::render::mesh_view_bindings::depth_prepass_texture;
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> a: vec4<f32>; // kind: 0 steam, 1 dust, 2 rays, 3 glow of the garland; strength, aspect; w: 1 = green lights that fly and blink
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var ns: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<storage, read> sky: array<vec4<f32>>; // x: 0 night, 1 day; y: the turn of the sky; z: how red the light is
fn n(p: vec2<f32>) -> f32 { return textureSampleLevel(noise, ns, p, 0.0).r; }
// 1 where nothing stands before the sky.
@if(DEPTH_PREPASS)
fn open_sky(q: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(depth_prepass_texture)); let d = textureLoad(depth_prepass_texture, vec2<i32>(clamp(q, vec2(0.0), vec2(0.999)) * size), 0);
    return select(0.0, 1.0, d * 60.0 < view.clip_from_view[3][2]);
}
@if(!DEPTH_PREPASS)
fn open_sky(q: vec2<f32>) -> f32 { return 1.0; }
// Light that comes straight at the player over the islands: the house and the clouds cut it into rays. 
fn rays(at: vec2<f32>) -> vec3<f32> {
    let day = sky[0].x; let now = sky[0].y; let moon = day < 0.47;
    let up = select(smoothstep(0.47, 0.62, day), 1.0 - smoothstep(0.30, 0.46, day), moon); if up <= 0.0 { return vec3(0.0); }
    let c = on_arc(select(now - 0.5, now - floor(now + 0.5), moon));
    let clip = view.clip_from_world * vec4(view.world_position.xyz + sky_way(c) * 50.0, 1.0); if clip.w <= 0.0 { return vec3(0.0); } let s = clip.xy / clip.w * vec2(0.5, -0.5) + 0.5;
    let p = at / view.viewport.zw; let wide = vec2(view.viewport.z / view.viewport.w, 1.0); let v = s - p; let far = length(v * wide);
    if far > 0.95 { return vec3(0.0); } let way = normalize(v * wide + 1e-5); let turn = globals.time * 0.0004;
    // broad and quiet: a few soft beams that show only at some distance, near the light itself there is just a glow
    let fan = mix(1.0, smoothstep(0.30, 0.70, n(way * 0.0075 + vec2(0.31 + turn, 0.62))), 0.55 * smoothstep(0.10, 0.42, far));
    let start = fract(52.9829 * fract(dot(at, vec2(0.06711, 0.00584)))); var sum = 0.0;
    for (var i = 0; i < 8; i++) { let q = p + v * (f32(i) + start) / 8.0; sum += open_sky(q) * exp(-length((s - q) * wide) * 2.2); }
    let red = sky[0].z; let warm = mix(vec3(1.0, 0.88, 0.66), vec3(1.0, 0.52, 0.28), red);
    let color = select(warm * mix(0.20, 0.62, red), vec3(0.40, 0.58, 1.0) * 0.12, moon);
    return color * up * (sum / 8.0) * fan * exp(-far * 1.2) * smoothstep(0.95, 0.45, far);
}
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    if a.x > 2.5 { // the glow around a bulb of the garland; the whole part of uv.x is its number
        let own = floor(in.uv.x * 0.5) * 0.02 * 0.5; let q = vec2(in.uv.x - floor(in.uv.x * 0.5) * 2.0, in.uv.y) * 2.0 - 1.0; let d = length(q);
        let live = 0.88 + 0.12 * sin(globals.time * (0.6 + 0.7 * own) + own * 40.0);
        let soft = (exp(-d * d * 7.0) * 0.30 + exp(-d * d * 40.0) * 0.35) * smoothstep(1.0, 0.6, d);
        let blink = mix(1.0, smoothstep(-0.35, 0.65, sin(globals.time * (0.9 + 0.9 * own) + own * 70.0)), a.w);
        return vec4(mix(vec3(1.0, 0.46, 0.16), vec3(0.74, 1.0, 0.24), a.w) * soft * live * blink * a.y * (1.0 - sky[0].x), 0.0);
    }
    if a.x > 1.5 { return vec4(rays(in.position.xy) * a.y, 0.0); }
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
