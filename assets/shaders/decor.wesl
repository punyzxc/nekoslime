// Things that stand around in places: cloth, wood, china, leaves, windows, lamps. Lit by real lights, the cats add their own glow.
// Red of the vertex colour is the baked soft shadow.
import bevy_pbr::render::{
    forward_io::FragmentOutput,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings as vb,
};
import super::edge::{Inside, whole};
import super::field::{pieces, body_sd};
struct Look { kind: vec4<f32>, a: vec4<f32>, b: vec4<f32>, at: vec4<f32>, day: vec4<f32>, up: vec4<f32>, low: vec4<f32>, up_day: vec4<f32>, low_day: vec4<f32> } // up, low: light from the sky and from the floor by night and by day; kind: what it is (see fragment), its own number, -, how much of the cats' glow it takes; b.w roughness; at: centre of a drawing and its size
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> look: Look;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var wood_a: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var wood_s: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var wood_n: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var noise: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var noise_s: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var<storage, read> sky: array<vec4<f32>>; // x: 0 night, 1 day; y: the turn of the sky, 0 midnight, 0.5 noon; z: how red the light is; w: 1 in the evening

fn h2(p: vec2<f32>) -> f32 { return textureLoad(noise, vec2<i32>(p * 17.0 + 512.0) & vec2(255), 0).r; }
fn vn(p: vec2<f32>) -> f32 {
    let i = floor(p); let f = fract(p); let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return textureSampleLevel(noise, noise_s, (i + u + 0.5) / 256.0, 0.0).r;
}
fn fbm(p: vec2<f32>) -> f32 { return vn(p) * 0.55 + vn(p * 2.1 + 3.1) * 0.29 + vn(p * 4.3 + 7.7) * 0.16; }
// The same noise for patterns on things: grains smaller than a pixel would sparkle when the camera moves, so they fade into their middle tone.
fn va(p: vec2<f32>) -> f32 { let w = fwidth(p); return mix(vn(p), 0.5, smoothstep(0.35, 0.95, max(w.x, w.y))); }
fn fba(p: vec2<f32>) -> f32 { return va(p) * 0.55 + va(p * 2.1 + 3.1) * 0.29 + va(p * 4.3 + 7.7) * 0.16; }
fn sg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 { let h = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0); return length(p - a - (b - a) * h); }
fn egg(p: vec2<f32>, c: vec2<f32>, r: vec2<f32>) -> f32 { return (length((p - c) / r) - 1.0) * min(r.x, r.y); }
fn smin(a: f32, b: f32, k: f32) -> f32 { let h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * k * 0.25; }

// ---- behind the glass: a blurred evening town. p in metres of the window, y up from its sill
fn towers(p: vec2<f32>, wide: f32, soft: f32, seed: f32) -> f32 {
    let i = floor(p.x / wide); let f = fract(p.x / wide); let top = 0.5 + 1.5 * h2(vec2(i, seed));
    return smoothstep(0.0, soft / wide, f) * smoothstep(0.0, soft / wide, 1.0 - f) * smoothstep(top + soft, top - soft, p.y);
}
fn town(p: vec2<f32>) -> vec3<f32> {
    var c = mix(vec3(0.060, 0.085, 0.34), vec3(0.155, 0.20, 0.62), smoothstep(-0.1, 1.9, p.y + 0.35 * (vn(p * 1.1 + 3.0) - 0.5)));
    c = mix(c, vec3(0.10, 0.145, 0.50), 0.75 * towers(p, 0.52, 0.10, 3.0));
    c = mix(c, vec3(0.045, 0.060, 0.26), 0.80 * towers(p + vec2(0.21, 0.30), 0.38, 0.05, 11.0));
    for (var l = 0; l < 2; l++) { // lamps and windows out of focus: big soft discs
        let g = p / (0.24 + 0.17 * f32(l)) + f32(l) * 5.3; let i = floor(g); let k = h2(i + 21.0 + f32(l) * 9.0);
        if k < 0.60 || p.y > 1.60 { continue; }
        let o = 0.3 + 0.4 * vec2(h2(i + 2.0), h2(i + 6.0)); let r = 0.10 + 0.14 * h2(i + 4.0);
        let warm = mix(vec3(1.0, 0.40, 0.15), vec3(1.0, 0.62, 0.34), h2(i + 8.0));
        c += mix(warm, vec3(0.45, 0.55, 1.0), step(0.93, k)) * smoothstep(r, r * 0.72, length(fract(g) - o)) * (0.75 + 2.6 * (k - 0.60));
    }
    return c;
}
fn rain(p: vec2<f32>, t: f32) -> vec3<f32> {
    var push = vec2(0.0); var spark = 0.0;
    for (var l = 0; l < 2; l++) { // drops that sit on the glass
        let s = 15.0 + 13.0 * f32(l); let g = p * vec2(s, s * 0.8) + f32(l) * 3.7; let i = floor(g); let k = h2(i + 31.0 * f32(l));
        let life = fract(k * 7.0 + t * (0.03 + 0.05 * k)); let r = (0.12 + 0.20 * h2(i + 3.0)) * smoothstep(0.0, 0.1, life) * smoothstep(1.0, 0.8, life);
        let d = (fract(g) - 0.25 - 0.5 * vec2(h2(i + 1.0), h2(i + 5.0))) * vec2(1.0, 0.78); let e = length(d) / max(r, 0.01);
        if e < 1.0 && k > 0.62 { push = d / max(r, 0.01) * 0.20; spark += smoothstep(0.42, 0.0, length(d / max(r, 0.01) - vec2(-0.35, 0.42))) * 0.55; }
    }
    { // drops that run down and leave a trail
        let g = p.x * 6.5; let i = floor(g); let k = h2(vec2(i, 40.0)); let run = fract(t * (0.035 + 0.06 * k) + k * 9.0) * 1.5;
        let y = p.y / 2.6; let head = 1.15 - run; let bend = 0.10 * sin(p.y * 7.0 + k * 40.0) + 0.05 * sin(p.y * 17.0 + k * 20.0);
        let x = fract(g) - 0.5 - bend; let tail = smoothstep(0.075, 0.02, abs(x)) * smoothstep(head, head + 0.03, y) * smoothstep(head + 0.55, head + 0.05, y);
        let drop = length(vec2(x, (y - head) * 17.0)); push += vec2(x * 1.6, 0.05) * tail;
        if drop < 0.16 { push = vec2(x, (y - head) * 17.0) * 1.8; spark += smoothstep(0.08, 0.0, length(vec2(x + 0.05, (y - head) * 17.0 - 0.06))) * 0.8; }
    }
    var c = town(p + push);
    for (var l = 0; l < 3; l++) { // rain in the air: thin bright threads
        let fl = f32(l); let g = vec2(p.x * (26.0 + 15.0 * fl) + p.y * 0.8, p.y * (1.7 - 0.3 * fl) + t * (2.6 + 0.7 * fl)); let i = floor(g); let k = h2(i + fl * 19.0);
        let f = fract(g); c += vec3(0.42, 0.52, 1.0) * smoothstep(0.20, 0.0, abs(f.x - 0.5)) * smoothstep(0.0, 0.5, f.y) * smoothstep(1.0, 0.75, f.y) * step(0.45, k) * (0.34 - 0.07 * fl);
    }
    return c * 1.05 + vec3(0.62, 0.72, 1.0) * spark * 0.7;
}
// ---- the same town in the morning: a clear sky, soft clouds, pale roofs and gardens
fn morning(p: vec2<f32>, t: f32) -> vec3<f32> {
    var c = mix(vec3(1.05, 0.90, 0.74), vec3(0.42, 0.66, 1.02), smoothstep(0.15, 1.9, p.y));
    let q = vec2(p.x * 0.55 + t * 0.006, p.y * 1.5); let puff = smoothstep(0.42, 0.72, fbm(q * 2.2 + 4.0) + 0.10 * vn(q * 9.0));
    c = mix(c, vec3(1.14, 1.06, 1.02), puff * smoothstep(0.35, 0.9, p.y));
    c = mix(c, vec3(0.80, 0.72, 0.86), 0.55 * towers(p, 0.52, 0.10, 3.0));
    c = mix(c, vec3(0.92, 0.74, 0.70), 0.70 * towers(p + vec2(0.21, 0.42), 0.38, 0.05, 11.0));
    let hill = 0.26 + 0.12 * vn(vec2(p.x * 2.1, 3.0)) + 0.05 * vn(vec2(p.x * 9.0, 8.0));
    return mix(c, vec3(0.42, 0.60, 0.34) * (0.8 + 0.5 * vn(p * 9.0)), smoothstep(hill + 0.07, hill - 0.07, p.y)) * 1.25;
}
// ---- around the islands. p in metres of the backdrop
fn stars(p: vec2<f32>, t: f32) -> vec3<f32> {
    var c = vec3(0.0);
    for (var l = 0; l < 2; l++) {
        let g = p * (2.6 + 2.3 * f32(l)) + f32(l) * 9.1; let i = floor(g); let k = h2(i + 5.0 + f32(l) * 33.0); if k < 0.66 { continue; }
        let d = length(fract(g) - 0.3 - 0.4 * vec2(h2(i + 1.0), h2(i + 9.0))); let r = 0.030 + 0.055 * (k - 0.66) * 3.0;
        c += mix(vec3(0.75, 0.78, 1.0), vec3(1.0, 0.86, 0.80), h2(i + 3.0)) * (smoothstep(r, 0.0, d) * 1.5 + 0.10 * exp(-d * d * 60.0)) * (0.62 + 0.38 * sin(t * (0.5 + 1.1 * k) + k * 60.0));
    }
    return c;
}
// The way over the islands, in turns from the highest point: both come up on the left and go down behind the house.
fn on_arc(turn: f32) -> vec2<f32> { let a = turn * 6.28319; return vec2(15.2, 7.0) + vec2(sin(a) * 5.2, cos(a) * 6.5); }
fn heaven(p: vec2<f32>, t: f32, day: f32) -> vec3<f32> {
    let h = p.y - 8.0; let q = vec2(p.x * 0.30 + t * 0.004, h * 0.62); let mist = fbm(q * 2.0 + 3.0 + 0.6 * vec2(vn(q * 1.7), vn(q * 1.7 + 8.0)));
    let now = sky[0].y; let evening = sky[0].w; // now: 0 the middle of the night, 0.5 noon
    var c = vec3(0.0);
    if day < 0.5 { // the night and its stars
        c = mix(vec3(0.075, 0.165, 0.42), vec3(0.012, 0.036, 0.135), smoothstep(-3.0, 6.5, h)) + vec3(0.06, 0.13, 0.30) * smoothstep(0.45, 0.80, mist) * 0.5;
        if day < 0.45 { c += stars(p, t) * (1.0 - 0.8 * smoothstep(0.42, 0.7, mist)) * smoothstep(-3.0, 3.0, h) * (1.0 - smoothstep(0.10, 0.45, day)); }
    }
    if day > 0.0 && day < 1.0 { // dawn is apricot and rose, the evening is deeper
        let low = mix(mix(vec3(1.18, 0.56, 0.32), vec3(1.20, 0.38, 0.20), evening), mix(vec3(0.96, 0.46, 0.46), vec3(0.78, 0.26, 0.40), evening), smoothstep(-4.0, 0.5, h));
        var red = mix(low, mix(vec3(0.78, 0.52, 0.66), vec3(0.42, 0.26, 0.56), evening), smoothstep(-1.0, 3.0, h)); red = mix(red, vec3(0.18, 0.32, 0.66), smoothstep(1.5, 7.0, h));
        red += vec3(1.0, 0.46, 0.30) * smoothstep(0.45, 0.80, mist) * 0.40; c = mix(c, red, smoothstep(0.06, 0.48, day));
    }
    if day > 0.5 {
        var noon = mix(vec3(0.74, 0.94, 1.02), vec3(0.17, 0.50, 0.96), smoothstep(-5.0, 6.5, h)); noon = mix(noon, vec3(0.94, 0.97, 1.00), smoothstep(0.42, 0.78, mist) * 0.40) * 0.86;
        c = mix(c, noon, smoothstep(0.52, 0.98, day));
    }
    let moon = p - on_arc(now - floor(now + 0.5)); let m = length(moon); let sun = p - on_arc(now - 0.5); let s = length(sun);
    if m < 6.0 && day < 0.6 { // only a thin crescent, the dark side is the sky itself
        let up = 1.0 - smoothstep(0.38, 0.60, day); let bite = length(moon - vec2(0.34, 0.15));
        c += up * (vec3(1.40, 1.26, 0.90) * smoothstep(0.74, 0.70, m) * smoothstep(0.625, 0.665, bite) + vec3(0.20, 0.30, 0.52) * exp(-m * 1.2) * 0.40);
    }
    if day > 0.3 {
        let on = smoothstep(0.32, 0.46, day); let warm = mix(vec3(1.0, 0.42, 0.16), vec3(1.0, 0.86, 0.52), smoothstep(0.50, 0.96, day));
        c += on * warm * (smoothstep(0.90, 0.84, s) * 2.0 + exp(-s * 0.75) * 0.70 + exp(-s * 0.22) * 0.35 * (1.0 - smoothstep(0.6, 1.0, day)));
    }
    return c;
}
// ---- drawings, p in a box -1..1
fn head(p: vec2<f32>) -> f32 { // the head of a cat, for the mug
    let q = vec2(abs(p.x), p.y); let e = max(dot(q - vec2(0.42, 0.62), normalize(vec2(0.86, 0.42))), max(dot(q - vec2(0.42, 0.62), normalize(vec2(-0.62, 0.62))), -(q.y + 0.1))) - 0.06;
    return smin(egg(p, vec2(0.0, -0.10), vec2(0.72, 0.56)), e, 0.10);
}
fn smile(p: vec2<f32>) -> f32 { // closed eyes, a nose and a mouth
    let q = vec2(abs(p.x), p.y); let eye = abs(length((q - vec2(0.34, -0.10)) * vec2(1.0, 1.25)) - 0.13) - 0.026;
    let mouth = abs(length(q - vec2(0.075, -0.10)) - 0.075) - 0.022;
    return min(max(eye, -(q.y + 0.08)), max(mouth, q.y + 0.11));
}
@fragment
fn fragment(point: Inside, @builtin(front_facing) front: bool) -> FragmentOutput {
    let in = whole(point);
    var pbr = pbr_input_from_standard_material(in, front);
    let P = in.world_position.xyz; let K = look.kind.x; var N = normalize(in.world_normal) ; if !front { N = -N; }
    var c = mix(look.a.rgb, look.day.rgb, sky[0].x); var rough = look.b.w; var light = vec3(0.0); var glow = 1.0; var fuzz = 0.0;
    let day = sky[0].x; let soft = in.color.r;
    if K > 0.5 && K < 1.5 { // boards: kind.y how wide, at.x along x, y or z, at.y side by side along z, x or y
        let along = select(select(P.z, P.y, look.at.x < 1.5), P.x, look.at.x < 0.5); let side = select(select(P.y, P.x, look.at.y < 1.5), P.z, look.at.y < 0.5);
        let row = floor(side / look.kind.y); let f = fract(side / look.kind.y); let id = h2(vec2(row, 3.0));
        let uv = vec2(along * 0.16 + id * 3.71, (floor(id * 7.99) + mix(0.03, 0.97, f)) / 8.0);
        let s = textureSample(wood_n, wood_s, uv).rgb; let w = textureSample(wood_a, wood_s, uv).rgb; let e = min(f, 1.0 - f) * look.kind.y;
        c = mix(vec3(dot(w, vec3(0.2126, 0.7152, 0.0722))), w, 0.55) * 2.2 * c * (0.86 + 0.28 * id) * mix(0.55, 1.0, smoothstep(0.0, 0.014, e)); rough = clamp(s.z + look.b.w - 0.5, 0.25, 1.0);
        N = normalize(N + (s.xyx * 2.0 - 1.0) * vec3(1.0, 0.0, 1.0) * 0.05);
    } else if K > 1.5 && K < 2.5 { // brushed wool
        let u = in.uv * vec2(7.3, 1.0); let tuft = fba(u * 11.0); let lint = fba(u * vec2(150.0, 90.0)); let hair = va(u * vec2(320.0, 60.0) + 7.0 * tuft);
        c *= 0.62 + 0.26 * tuft + 0.34 * lint + 0.16 * hair; rough = 0.97; fuzz = 0.34;
        N = normalize(N + vec3(lint - 0.42, hair - 0.45, tuft - 0.42) * 0.22);
    } else if K > 2.5 && K < 3.5 { // the plaid
        let u = in.uv * look.at.w; let f = abs(fract(u) - 0.5); let band = smoothstep(vec2(0.262), vec2(0.238), f); let thin = smoothstep(vec2(0.026), vec2(0.014), abs(f - 0.375));
        let weave = fba(in.uv * vec2(40.0, 700.0)) + fba(in.uv * vec2(700.0, 40.0));
        c = mix(look.a.rgb, look.b.rgb, 0.5 * (band.x + band.y)); c = mix(c, look.at.rgb, 0.16 * (thin.x + thin.y)) * (0.72 + 0.30 * weave); rough = 0.95; fuzz = 0.22;
    } else if K > 3.5 && K < 4.5 { // the window
        let w = in.uv;
        if day < 1.0 { light = rain(w, vb::globals.time) * (1.0 - day); } if day > 0.0 { light += morning(w, vb::globals.time) * day; } light *= look.b.x * mix(vec3(1.0), vec3(1.45, 0.78, 0.60), sky[0].z);
        c = vec3(0.01); rough = 0.2; glow = 0.0;
    } else if K > 4.5 && K < 5.5 { // the cloth of a lamp shade with a bulb behind it: at.y where, at.w how far it reaches
        let h = (P.y - look.at.y) / look.at.w; let thread = 0.90 + 0.12 * va(vec2(atan2(P.x - look.at.x, P.z - look.at.z) * 90.0, P.y * 60.0)) + 0.06 * va(vec2(P.x * 30.0, P.y * 420.0));
        light = mix(look.a.rgb, look.b.rgb, exp(-h * h * 1.8)) * look.kind.y * (0.42 + 0.80 * exp(-h * h)) * thread * mix(1.0, 0.10, day); c *= mix(0.5, 1.0, day) * thread; rough = 0.95;
    } else if K > 5.5 && K < 6.5 { // a leaf with a midrib
        let rib = smoothstep(0.07, 0.0, abs(in.uv.x)); let vein = smoothstep(0.30, 0.0, abs(fract((in.uv.y - abs(in.uv.x) * 0.45) * 7.0) - 0.5)) * 0.5;
        c *= (0.80 + 0.42 * rib + 0.10 * vein) * (0.85 + 0.4 * vn(in.uv * 3.0 + look.kind.y + P.xy * 3.0)); rough = 0.40;
    } else if K > 6.5 && K < 7.5 { // china with a drawing: 1 the head of a cat, 2 a sleepy face
        let p = (P.xy - look.at.xy) / look.at.w; let aa = fwidth(p.x) + 0.012;
        let d = select(smile(p), max(head(p), -smile(p)), look.kind.y < 1.5);
        c = mix(c, look.b.rgb, smoothstep(aa, -aa, d) * smoothstep(0.1, 0.4, N.z));
    } else if K > 7.5 && K < 8.5 { // heavy cloth: the curtain
        c *= 0.75 + 0.5 * fba(in.uv * vec2(60.0, 9.0)); rough = 0.9; fuzz = 0.12;
    } else if K > 9.5 && K < 10.5 { // a cloud: a, b its shadow and light by night, day, at the same by day. Light wanders inside it, so nothing here is hard
        let V = normalize(vb::view.world_position.xyz - P); let q = P.xy * 1.3 + vec2(vb::globals.time * 0.012, 0.0); let curl = vec3(fbm(q * 2.3), fbm(q * 2.3 + 5.0), 0.5) - 0.5;
        let M = normalize(N + curl * 0.75); let lit = smoothstep(-0.55, 0.95, dot(M, normalize(vec3(-0.45, 0.80, 0.40)))) * (0.55 + 0.45 * soft);
        let low = smoothstep(-0.9, 0.5, M.y); let edge = pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 2.2);
        let shadow = mix(look.a.rgb, look.day.rgb * 1.25, day); let bright = mix(look.b.rgb, look.at.rgb, day);
        light = mix(shadow * (0.62 + 0.38 * low), bright, lit) + bright * edge * 0.30;
        light += vec3(1.0, 0.46, 0.22) * exp(-dot(P - vec3(0.95, -0.6, 0.4), P - vec3(0.95, -0.6, 0.4)) * 0.20) * 0.10 * (1.0 - day); // the home warms what floats near it
        c = vec3(0.0); rough = 1.0;
    } else if K > 10.5 { light = heaven(in.uv, vb::globals.time, day); c = vec3(0.0); rough = 1.0;
    } else if K > 8.5 { light = c * look.kind.y * mix(1.0, 0.10 + look.at.x, day); c *= 0.2; } // a lamp; at.x: how much of it is left by day
    if K > 9.5 || (K > 3.5 && K < 4.5) { // the sky, clouds and the window shine by themselves, lamps have nothing to add
        var own: FragmentOutput; own.color = main_pass_post_lighting_processing(pbr, vec4(light, 1.0)); return own;
    }
    if K > 5.5 && K < 6.5 { rough = max(rough, 0.55); }
    // at the edge of a round thing a smooth normal may look away from the player, and such a point catches the lamp and sparkles: turn it back
    let V = normalize(vb::view.world_position.xyz - P); N = normalize(N + V * max(0.06 - dot(N, V), 0.0) * 1.05);
    pbr.material.base_color = vec4(c, 1.0); pbr.material.perceptual_roughness = rough; pbr.N = N;
    var shade = mix(0.30, 1.0, soft * soft); var warm = vec3(0.0); // shadows of soft things are never black
    if glow * look.kind.w > 0.0 { // the cats shine on whatever is near and darken the crease under them
        for (var id = 0u; id < 3u; id++) { // the third one is the small green visitor
            let o = P - pieces[id].nodes[0].xyz; if dot(o, o) > select(4.0, 0.7, id == 2u) { continue; }
            let d = max(body_sd(id, P + N * 0.03), 0.0); shade *= mix(1.0, 0.55 + 0.45 * smoothstep(0.0, 0.16, d), select(0.0, 1.0, o.y < 0.2));
            let toward = clamp(dot(N, normalize(pieces[id].nodes[0].xyz + vec3(0.0, 0.25, 0.0) - P)) * 0.6 + 0.4, 0.0, 1.0);
            warm += mix(pieces[id].color.rgb, vec3(1.0, 0.42, 0.62), 0.45) * exp(-d * 4.6) * toward;
        }
    }
    pbr.diffuse_occlusion *= shade;
    var col = apply_pbr_lighting(pbr).rgb * mix(0.6, 1.0, shade);
    // light from everywhere: cool from above, warm from the floor, so a form can be read even in the shadow
    let sides = smoothstep(-1.0, 1.0, N.y); col += c * mix(mix(look.low.rgb, look.low_day.rgb, day), mix(look.up.rgb, look.up_day.rgb, day), sides) * shade;
    if K > 5.5 && K < 6.5 { col += c * vec3(1.0, 0.62, 0.36) * look.b.x * (0.35 + 0.65 * smoothstep(0.2, 1.0, abs(N.y))); } // light comes through a leaf
    if fuzz > 0.0 { // hairs at the edge of soft cloth catch the light
        let rim = pow(1.0 - clamp(dot(N, V), 0.0, 1.0), 2.5); col += c * mix(vec3(1.0, 0.78, 0.86), vec3(1.0), day) * rim * fuzz * shade;
    }
    // a thin edge may still catch the lamp in one point, and the blur would make a square of it: nothing shines brighter than its own colour allows
    col = clamp(col, vec3(0.0), c * 2.2 + 0.10 + 1.6 * (1.0 - rough) * (1.0 - rough));
    col += c * warm * look.kind.w * mix(1.0, 0.45, day) + light;
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, vec4(col, 1.0));
    return out;
}
