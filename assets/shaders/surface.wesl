import bevy_pbr::render::{
    forward_io::FragmentOutput,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings as vb,
};
import super::edge::{Inside, whole};
import super::field::{Received, pieces, ground, KEY_DIR};
struct Surf { kind: vec4<f32>, a: vec4<f32>, b: vec4<f32> } // x: 0 rim, 1 cells, 2 linen, 3 desk, 4 plain, 5 leaf, 6 glowing, 7 bulb, 8 moss
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> surf: Surf;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var wood_a: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var wood_s: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var wood_n: texture_2d<f32>;

@group(constants::MATERIAL_BIND_GROUP) @binding(105) var noise: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var noise_s: sampler;

@group(constants::MATERIAL_BIND_GROUP) @binding(107) var lightmap: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var<storage, read> sky: array<vec4<f32>>; // x: 0 night, 1 day; the second one, x: 1 = the light comes through leaves
fn lit(at: vec3<f32>, N: vec3<f32>, wall: bool) -> Received {
    // what lies on the ground under a round corner of the box gets the light from beside the box and not from its floor
    var P = at; let deep = max(abs(P.x), abs(P.z)); if P.y < -0.30 && deep < 2.37 { P = vec3(P.x * 2.37 / deep, P.y, P.z * 2.37 / deep); }
    let lo = vec2(-7.0, -5.2); let sz = vec2(14.0, 10.0);
    let a = clamp((P.xz - KEY_DIR.xz / KEY_DIR.y * (P.y - ground(P.xz)) - lo) / sz, vec2(0.003), vec2(0.997));
    let b = clamp((P.xz - lo) / sz, vec2(0.003), vec2(0.997));
    let l = textureSampleLevel(lightmap, noise_s, a * vec2(1.0, 0.5), 0.0); let m = textureSampleLevel(lightmap, noise_s, b * vec2(1.0, 0.5) + vec2(0.0, 0.5), 0.0);
    // colour travels only with the lamp's own light: none in the shadow of a wall, none on a face turned away
    let key = select(1.0 - l.a, smoothstep(0.0, 0.15, dot(N, KEY_DIR)), wall);
    return Received(mix(vec3(1.0), l.rgb, key), m.a, m.rgb);
}
fn h2(p: vec2<f32>) -> f32 { return textureLoad(noise, vec2<i32>(p * 17.0 + 512.0) & vec2(255), 0).r; }
fn vn(p: vec2<f32>) -> f32 { // value noise from a small tiling texture: one fetch instead of four hashes
    let i = floor(p); let f = fract(p); let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return textureSampleLevel(noise, noise_s, (i + u + 0.5) / 256.0, 0.0).r;
}
fn fbm(p: vec2<f32>) -> f32 { return vn(p) * 0.55 + vn(p * 2.1 + 3.1) * 0.29 + vn(p * 4.3 + 7.7) * 0.16; }
// Threads finer than a pixel would sparkle when the camera moves, so they fade into their middle tone.
fn va(p: vec2<f32>) -> f32 { let w = fwidth(p); return mix(vn(p), 0.5, smoothstep(0.35, 0.95, max(w.x, w.y))); }
fn fba(p: vec2<f32>) -> f32 { return va(p) * 0.55 + va(p * 2.1 + 3.1) * 0.29 + va(p * 4.3 + 7.7) * 0.16; }
fn fold_h(u: vec2<f32>) -> f32 { // soft creases of a cloth that was thrown on the table, flat under the box
    let w = u + vec2(vn(u * 0.35 + 2.0), vn(u * 0.35 + 9.0)) * 2.4;
    let a = (vn(vec2(dot(w, vec2(0.30, 0.22)), dot(w, vec2(-0.05, 0.08)))) - 0.5) * 5.0; let b = (vn(vec2(dot(w, vec2(-0.20, 0.42)), dot(w, vec2(0.09, 0.05))) + 5.0) - 0.5) * 5.0;
    return (exp(-a * a) + exp(-b * b) * 0.7) * smoothstep(2.4, 4.4, max(abs(u.x), abs(u.y)));
}
// By night everything rests in a blue dusk around the pool of the lamp, by day the window lays soft squares of sun on the cloth.
const LAMP_AT: vec2<f32> = vec2(-3.15, -3.20);
const LAMP: vec3<f32> = vec3(2.05, 1.42, 0.90);
const MOON: vec3<f32> = vec3(0.16, 0.24, 0.42);
fn lamplight(gp: vec2<f32>) -> f32 { let d = gp - LAMP_AT; return 1.0 / (1.0 + dot(d, d) * mix(0.055, 0.085, sky[1].x)); } // under the open sky nothing gives the light back
const DUSK: vec3<f32> = vec3(0.50, 0.58, 0.80);
const DAY: vec3<f32> = vec3(0.88, 0.88, 0.85);
const NOON: vec3<f32> = vec3(1.78, 1.54, 1.20);
fn panes(p: vec2<f32>, c: vec2<f32>, cell: vec2<f32>, n: vec2<f32>) -> f32 {
    let d = p - c; let r = vec2(dot(d, vec2(0.95, 0.31)), dot(d, vec2(-0.31, 0.95))) / cell;
    let k = clamp(floor(r + n * 0.5), vec2(0.0), n - 1.0) - n * 0.5 + 0.5;
    let q = smoothstep(vec2(0.56), vec2(0.34), abs(r - k)); return q.x * q.y;
}
fn sunlit(gp: vec2<f32>) -> f32 {
    if sky[1].x > 0.5 { return smoothstep(0.47, 0.66, vn(gp * 0.62 + vec2(3.1, 7.7)) * 0.62 + vn(gp * 1.45 + 1.9) * 0.38); } // soft round spots between the leaves
    let leaves = smoothstep(0.26, 0.62, vn(gp * 0.85 + 5.3) * 0.75 + vn(gp * 2.3 + 1.7) * 0.25);
    return (panes(gp, vec2(-4.15, 0.75), vec2(1.45, 1.65), vec2(2.0, 3.0)) + 0.20 * panes(gp, vec2(0.9, -0.5), vec2(1.45, 1.6), vec2(2.0, 2.0))) * mix(0.25, 1.0, leaves);
}
// Lamps are switched off by day, only the room itself gets brighter.
fn look_day(kind: vec4<f32>) -> f32 { return select(kind.y * 0.06, 0.62, kind.z > 100.0); }
// Quiet wood: less yellow, softer grain.
fn calm(c: vec3<f32>, keep: f32) -> vec3<f32> { return mix(vec3(dot(c, vec3(0.2126, 0.7152, 0.0722))), c, keep); }
struct Wood { c: vec3<f32>, n: vec2<f32>, r: f32 }
fn wood(along: f32, across01: f32, id: f32, scale: f32) -> Wood {
    let row = floor(fract(id * 7.13) * 8.0);
    let uv = vec2(along * scale / 8.0 + fract(id * 3.71), (row + mix(0.02, 0.98, across01)) / 8.0);
    let s = textureSample(wood_n, wood_s, uv).rgb;
    var w: Wood; w.c = textureSample(wood_a, wood_s, uv).rgb; w.n = s.xy * 2.0 - 1.0; w.r = s.z; return w;
}
// Where the carried cat would land: bit n of the mask is cell n, row by row. Returns the strength of the light.
fn chosen(mask: u32, c: vec2<i32>) -> bool { return all(c >= vec2(0)) && all(c < vec2(4)) && ((mask >> u32(c.y * 4 + c.x)) & 1u) == 1u; }
fn landing(g: vec2<f32>, bits: f32) -> f32 {
    let mask = u32(bits); let c = vec2<i32>(floor(g)); if mask == 0u || !chosen(mask, c) { return 0.0; }
    let f = fract(g); var d = 1.0; // distance to the outline of the whole footprint
    if !chosen(mask, c - vec2(1, 0)) { d = min(d, f.x); } if !chosen(mask, c + vec2(1, 0)) { d = min(d, 1.0 - f.x); }
    if !chosen(mask, c - vec2(0, 1)) { d = min(d, f.y); } if !chosen(mask, c + vec2(0, 1)) { d = min(d, 1.0 - f.y); }
    return 0.16 + 0.30 * exp(-d * 7.0) + 0.75 * smoothstep(0.030, 0.050, d) * smoothstep(0.105, 0.080, d);
}
@fragment
fn fragment(point: Inside, @builtin(front_facing) front: bool) -> FragmentOutput {
    let in = whole(point);
    var pbr = pbr_input_from_standard_material(in, front);
    let P = in.world_position.xyz; var N = normalize(in.world_normal);
    var c = surf.a.rgb; var rough = surf.b.w; var fuzz = 0.0; let K = select(surf.kind.x, 4.0, surf.kind.x > 7.5);
    var soft = 1.0; // baked shadow of soft things
    @if(VERTEX_COLORS)
    soft = in.color.r;
    if surf.kind.x > 7.5 { // moss: two shades that flow into each other, no grain
        c = mix(surf.a.rgb, surf.b.rgb, smoothstep(0.36, 0.66, vn(P.xz * 0.50 + 4.0) * 0.66 + vn(P.xz * 1.20 + 9.0) * 0.34)); rough = 0.96; fuzz = 0.30;
    }
    if K < 0.5 { // the frame: four boards that meet at the corners
        let along_x = abs(P.z) > abs(P.x); let side = select(sign(P.x), sign(P.z) * 2.0, along_x) * 0.37 + 1.1;
        let across = select(P.x, P.z, along_x) + P.y; let al = select(P.z, P.x, along_x);
        let w = wood(al, fract(across * 0.9 + side), side, 1.0);
        let seam = smoothstep(0.004, 0.016, abs(abs(P.x) - abs(P.z)));
        c = mix(vec3(0.52), calm(w.c, 0.55) * 2.3, 0.72) * surf.a.rgb * mix(0.45, 1.0, seam); rough = w.r + 0.10;
        let ax = select(vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0), along_x);
        N = normalize(N + (ax * w.n.x + cross(N, ax) * w.n.y) * 0.14);
    } else if K < 1.5 {
        let g2 = P.xz + surf.kind.yz; let cell = floor(g2); let f = fract(g2);
        let w = wood(f.x + cell.x * 2.3 + cell.y, f.y, h2(cell + 4.0), 1.2);
        c = mix(vec3(0.33, 0.30, 0.31), calm(w.c, 0.50) * 1.5, 0.30) * surf.a.rgb * (0.93 + 0.14 * h2(cell + 9.0)); rough = w.r + 0.14;
        let q = abs(f - 0.5) - 0.5; let e = -max(q.x, q.y);
        let gr = 1.0 - smoothstep(0.004, 0.022, e);
        let bev = smoothstep(0.060, 0.016, e) * (1.0 - gr);
        let dir = select(vec3(0.0, 0.0, sign(f.y - 0.5)), vec3(sign(f.x - 0.5), 0.0, 0.0), q.x > q.y);
        c *= mix(1.0, 0.30, gr);
        N = normalize(N + dir * bev * 0.6 + vec3(w.n.x, 0.0, w.n.y) * 0.12);
    } else if K < 2.5 {
        let u = in.uv + vec2(0.0, 1.3); let s = u * 0.62; // the pattern hangs over the edge together with the cloth
        let f = abs(fract(s) - 0.5);
        let band = smoothstep(vec2(0.262), vec2(0.238), f);
        let px = fwidth(s); // a thin thread is never thinner than a pixel, it only gets paler
        let thin = smoothstep(vec2(0.014) + px, vec2(0.007), abs(f - 0.31)) * 0.010 / (0.010 + px * 0.5) + 0.6 * smoothstep(vec2(0.012) + px, vec2(0.006), f);
        let fh = fold_h(u); let fe = 0.12;
        let fold = vec2(fh - fold_h(u + vec2(fe, 0.0)), fh - fold_h(u + vec2(0.0, fe))) / fe;
        let slub = fba(u * vec2(3.0, 60.0)) + fba(u * vec2(60.0, 3.0));
        c = mix(surf.a.rgb, surf.b.rgb, clamp((thin.x + thin.y) * 0.17, 0.0, 1.0));
        c = mix(surf.a.rgb, surf.b.rgb, 0.5 * (band.x + band.y)); c *= 0.62 + 0.38 * slub; rough = 0.96; // a picnic cloth
        N = normalize(N + vec3(fold.x, 0.0, fold.y) * 0.60);
    } else if K < 3.5 {
        let pl = floor(P.z / 1.7); let w = wood(P.x + pl * 3.1, fract(P.z / 1.7), h2(vec2(pl, 2.0)), 0.62);
        let e = min(fract(P.z / 1.7), 1.0 - fract(P.z / 1.7)) * 1.7;
        c = w.c * surf.a.rgb * mix(0.3, 1.0, smoothstep(0.0, 0.02, e)); rough = w.r * 0.85; N = normalize(N + vec3(w.n.x, 0.0, w.n.y) * 0.35);
    }
    if K > 6.5 { // a bulb: warm all through by night, a drop of amber glass by day; uv.x is its own number
        let V = normalize(vb::view.world_position.xyz - P); let f = clamp(dot(N, V), 0.0, 1.0); let day = sky[0].x; let t = vb::globals.time;
        let live = 0.88 + 0.12 * sin(t * (0.6 + 0.7 * in.uv.x) + in.uv.x * 40.0);
        let heart = mix(vec3(1.0, 0.30, 0.055), vec3(1.0, 0.74, 0.38), f * f) * (0.35 + 0.95 * f * f) * surf.kind.y * live;
        let glass = mix(vec3(0.50, 0.20, 0.05), vec3(1.0, 0.66, 0.28), pow(f, 0.8));
        pbr.material.base_color = vec4(glass * 0.7, 1.0); pbr.material.perceptual_roughness = 0.12; pbr.N = N;
        let shine = apply_pbr_lighting(pbr).rgb;
        var own: FragmentOutput; own.color = main_pass_post_lighting_processing(pbr, vec4(shine * mix(0.5, 1.0, day) + heart * (1.0 - day) + glass * 0.42 * day, 1.0)); return own;
    }
    if K > 4.5 { // leaf: waxy blade with a midrib, lit through
        let rib = smoothstep(0.035, 0.0, abs(in.uv.x)); let vein = smoothstep(0.25, 0.0, abs(fract((in.uv.y - abs(in.uv.x) * 0.55) * 9.0) - 0.5)) * 0.5;
        c = c * (1.0 + 0.55 * rib + 0.18 * vein); rough = 0.42;
    }
    let r = lit(P, normalize(in.world_normal), K < 0.5);
    pbr.material.base_color = vec4(c, 1.0); pbr.material.perceptual_roughness = rough; pbr.N = N;
    pbr.diffuse_occlusion *= r.ao * mix(0.35, 1.0, soft);
    var col = apply_pbr_lighting(pbr).rgb;
    let gp = P.xz - KEY_DIR.xz / KEY_DIR.y * (P.y - ground(P.xz));
    let squares = sunlit(gp) * select(1.0, 0.25, K > 5.5); // a lamp has a light of its own
    let air = mix(DUSK * mix(vec3(0.62), vec3(0.30, 0.40, 0.56), sky[1].x) + LAMP * lamplight(gp) + MOON * squares * mix(1.0, 1.7, sky[1].x), mix(DAY, NOON, squares), sky[0].x) * mix(vec3(1.0), vec3(1.16, 0.84, 0.72), sky[0].z);
    if K > 0.5 && K < 1.5 && P.y > -0.01 { col = mix(col, col * 0.75 + surf.b.rgb, landing(P.xz + surf.kind.yz, surf.b.w)); }
    if K > 4.5 { col += c * vec3(1.0, 0.72, 0.30) * pow(max(dot(-N, KEY_DIR), 0.0), 1.0) * 1.3; }
    if K > 5.5 { let b = (P.y - surf.kind.z) / max(surf.kind.w, 0.01); col += mix(surf.a.rgb, surf.b.rgb, sky[0].x) * mix(surf.kind.y, look_day(surf.kind), sky[0].x) * (1.0 + 1.6 * exp(-b * b)); }
    if fuzz > 0.0 { let V = normalize(vb::view.world_position.xyz - P); col += c * pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 2.5) * fuzz; }
    col = col * mix(0.45, 1.0, soft) * mix(vec3(1.0), r.light, 0.95) * air * mix(1.0, r.ao, 0.7) + r.bleed * (c * 0.9 + 0.035);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, vec4(col, 1.0));
    return out;
}
