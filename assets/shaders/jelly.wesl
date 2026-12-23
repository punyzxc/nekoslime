import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings as vb,
    mesh_functions,
    view_transformations::position_world_to_clip,
};
import super::field::{pieces, field_grad, ear_of, ear_at, ears_out, body_sd, slime_sd, sigma_of, escape, smin, KEY_DIR, WIN_DIR, HEAD};

const GLOW: f32 = 0.66;   // own haze: keep it low, the body is clear
const SEE: f32 = 2.10;   // what is seen through the body
const EXT: f32 = 1.6;
const POCKET: f32 = 1.1;
const KEY_RGB: vec3<f32> = vec3(2.9, 2.35, 1.95);
const WIN_RGB: vec3<f32> = vec3(0.50, 0.50, 0.86);
const AMB_RGB: vec3<f32> = vec3(0.17, 0.14, 0.23);
// On the table the lamp always stands in the same place. In the room it is the lamp on the right by night and the window by day.
@if(LOAF)
fn key_dir(id: u32) -> vec3<f32> { return pieces[id].segs[0].xyz; }
@if(LOAF)
fn key_rgb(id: u32) -> vec3<f32> { return pieces[id].segs[1].rgb; }
@if(!LOAF)
fn key_dir(id: u32) -> vec3<f32> { return KEY_DIR; }
@if(!LOAF)
fn key_rgb(id: u32) -> vec3<f32> { return KEY_RGB; }
// light that stays inside: a calm core, brighter edges and a bright foot
const CORE: f32 = 0.06;
const EDGE: f32 = 0.95;
const FOOT: f32 = 0.42;
// Walk the view ray through the body: rgb = light scattered towards the eye, w = thickness.
fn gather(id: u32, P: vec3<f32>, N: vec3<f32>, V: vec3<f32>) -> vec4<f32> {
    let T = refract(-V, N, 1.0 / 1.36); let sigma = sigma_of(id); let ext = sigma + EXT;
    var t = 0.03;
    for (var i = 0; i < 12; i++) { let d = -slime_sd(id, P + T * t); if d < 0.004 { break; } t += max(d * 0.95, 0.025); }
    let phase = 0.55 + 0.9 * pow(clamp(dot(T, key_dir(id)) * 0.5 + 0.5, 0.0, 1.0), 3.0);
    var glow = vec3(0.0);
    for (var i = 0.0; i < 5.0; i += 1.0) {
        let s = t * (i + 0.5) / 5.0; let x = P + T * s;
        let lk = exp(-ext * escape(id, x, key_dir(id))); let lw = exp(-ext * escape(id, x, WIN_DIR));
        let la = exp(-sigma * max(-body_sd(id, x), 0.0) * 1.6);
        glow += (key_rgb(id) * lk * phase + WIN_RGB * lw + AMB_RGB * la) * exp(-ext * s * 0.8) / 5.0;
    }
    return vec4(glow, t);
}
@if(LOAF)
fn size_of(id: u32) -> f32 { return pieces[id].info.y; } // the mesh is made once, the cat may be bigger or smaller
@if(!LOAF)
fn size_of(id: u32) -> f32 { return 1.0; }
@if(LOAF)
fn deform(id: u32, v: vec3<f32>) -> vec3<f32> { // the way back from `into`
    let n = pieces[id].nodes[0]; let x = pieces[id].aux[0]; let k = clamp(v.y / pieces[id].form.z, 0.0, 1.3); let a = pieces[id].face.x;
    let g = x.z * (1.0 + (1.0 - n.w) * pieces[id].rest[0].w * (0.55 - k)); let u = vec3(v.x * g + x.x * k * k, v.y * n.w, v.z * g + x.y * k * k);
    return n.xyz + vec3(u.x * cos(a) - u.y * sin(a), u.x * sin(a) + u.y * cos(a), u.z);
}
// A turning cat goes round as a whole, never more than an eighth of a turn away from the mesh it wears. Only the tips of the ears stay upright.
@if(!LOAF)
fn spin_at(id: u32, v: vec3<f32>) -> f32 {
    let away = length(v.xz - pieces[id].rest[HEAD].xz);
    return pieces[id].face.x * (1.0 - smoothstep(0.64, 0.76, v.y) * smoothstep(0.62, 0.46, away));
}
@if(LOAF)
fn spin_at(id: u32, v: vec3<f32>) -> f32 { return 0.0; }
@if(!LOAF)
fn deform(id: u32, v: vec3<f32>) -> vec3<f32> {
    let n = u32(pieces[id].info.x);
    let h = clamp(v.y / 0.70, 0.0, 1.3);
    let spin = spin_at(id, v);
    let cs = cos(spin); let sn = sin(spin);
    var acc = vec3(0.0); var wsum = 0.0;
    for (var i = 0u; i < n; i++) {
        let r = pieces[id].rest[i].xyz; let p = pieces[id].nodes[i]; let x = pieces[id].aux[i];
        var w = max(1.0 - length(v.xz - r.xz) / 0.80, 0.0);
        w = w * w * (3.0 - 2.0 * w) + 1e-5;
        let u = v - r; let q = vec3(u.x * cs - u.z * sn, u.y, u.x * sn + u.z * cs);
        acc += w * (p.xyz + vec3(q.x * x.z + x.x * h * h, q.y * p.w, q.z * x.z + x.y * h * h));
        wsum += w;
    }
    return acc / wsum;
}
@if(LOAF)
fn ears_seen(id: u32) -> f32 { return 1.0; }
@if(!LOAF)
fn ears_seen(id: u32) -> f32 { return ears_out(id); }
fn hash3(n: f32) -> vec3<f32> { return fract(sin(vec3(n, n + 1.7, n + 4.1) * 12.9898) * 43758.5453); }
fn n3(p: vec3<f32>) -> f32 { return (sin(p.x * 1.7 + sin(p.y * 2.3 + p.z)) + sin(p.y * 1.9 + sin(p.z * 2.1 + p.x)) + sin(p.z * 1.6 + sin(p.x * 2.6 + p.y))) / 3.0; }

// 1 where two arms of the body meet, 0 away from there.
@if(LOAF)
fn elbow(id: u32, p: vec3<f32>) -> f32 { return 0.0; }
@if(!LOAF)
fn elbow(id: u32, p: vec3<f32>) -> f32 {
    var w = 0.0;
    for (var i = 0u; i < u32(pieces[id].info.y); i++) { let sg = pieces[id].segs[i]; if sg.z > 0.0 { w = max(w, smoothstep(0.66, 0.30, distance(p.xz, pieces[id].nodes[u32(sg.x)].xz))); } }
    return w;
}
@vertex
fn vertex(v_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(v_in, v_in.instance_index);
    let id = mesh_functions::get_tag(v_in.instance_index);
    // The mesh only supplies topology: every vertex is pulled onto the live field, so silhouette, normals and thickness always agree.
    let hd = pieces[id].rest[HEAD].xyz; let at = v.position * size_of(id);
    var src = at - hd; let sx = select(-1.0, 1.0, src.x >= 0.0); src.x = abs(src.x);
    let e0 = ear_at(id, sx, 0.0); let e1 = ear_at(id, sx, pieces[id].face.w);
    let ax = e0.b - e0.a; let along = dot(src - e0.a, ax) / dot(ax, ax); let foot = e0.a + ax * clamp(along, 0.0, 1.0);
    let w = smoothstep(0.05, 0.75, along) * (1.0 - smoothstep(0.15, 0.21, length(src - foot) / size_of(id)));
    src += (mix(e1.a, e1.b, clamp(along, 0.0, 1.2)) - (e0.a + ax * clamp(along, 0.0, 1.2))) * w; let melt = 1.0 - ears_seen(id);
    src = mix(src, e1.a + (src - e1.a) * 0.55, melt * w); src.x *= sx; // the skin of a melted ear lies down on the head
    var p = deform(id, src + hd);
    for (var i = 0; i < select(2, 4, melt > 0.02); i++) { let g = field_grad(id, p); p -= g.xyz * clamp(g.w, -0.08, 0.08) / max(dot(g.xyz, g.xyz), 0.15); }
    out.world_position = vec4(p, 1.0);
    var vn = normalize(field_grad(id, p).xyz);
    // where arms meet, a highlight would break into splinters: look at the body more broadly there
    let bend = elbow(id, p); if bend > 0.01 { vn = normalize(mix(vn, soft_grad(id, p, 0.17), bend)); }
    out.world_normal = vn;
    let vv = normalize(vb::view.world_position.xyz - p);
    out.color = gather(id, p, normalize(vn + vv * max(0.06 - dot(vn, vv), 0.0)), vv); // back side: take the rim value
    out.position = position_world_to_clip(p);
    let h = pieces[id].rest[HEAD].xyz;
    // the face looks at the player whatever the body does, so it is measured from the head in upright directions
    let sp = spin_at(id, at); let u = at.xz - h.xz; out.uv = vec2(u.x * cos(sp) - u.y * sin(sp), u.x * sin(sp) + u.y * cos(sp));
    // how much the far wall looks away from the lamp: it changes slowly, so it is asked here and not in every pixel
    let ray = refract(-vv, normalize(vn + vv * max(0.06 - dot(vn, vv), 0.0)), 1.0 / 1.36);
    out.uv_b = vec2(at.y, dot(normalize(field_grad(id, p + ray * max(out.color.a, 0.03)).xyz), -key_dir(id)));
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = v_in.instance_index;
    return out;
}

fn seg2(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let h = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0);
    return length(p - a - (b - a) * h);
}
fn arc(p: vec2<f32>, r: f32, half_w: f32) -> f32 { // opening down: "n"
    let x = clamp(p.x, -half_w, half_w);
    let y = sqrt(max(r * r - x * x, 0.0)) - sqrt(max(r * r - half_w * half_w, 0.0));
    return length(vec2(p.x - x, p.y - y));
}
// How far the picture behind the jelly is smeared. A portrait cat is thick: what stands behind it is a soft glow and never a stripe across the face.
@if(LOAF)
const HAZE: f32 = 0.0110;
@if(LOAF)
const LOOKS: i32 = 24; // so wide a smear needs more looks, or it turns into a pattern of dots
@if(!LOAF)
const HAZE: f32 = 0.0034;
@if(!LOAF)
const LOOKS: i32 = 10;
struct Face { ink: f32, white: f32, blush: f32, pink: f32 }
// Where a point of the skin lies on the face: x to the cat's left, y up. Puzzle cats look up from the box, portrait cats look at the player.
@if(LOAF)
fn on_face(q: vec3<f32>, id: u32) -> vec2<f32> { let r = pieces[id].form; return vec2(q.x, (q.y - r.z * 0.535) * 0.97 - (q.z - r.y) * 0.24) / (1.28 * r.w); }
@if(LOAF)
fn inner_ear(z: f32) -> f32 { return 1.0; }
@if(!LOAF)
fn inner_ear(z: f32) -> f32 { return smoothstep(-0.08, -0.22, z); }
// Portrait cats are big, so they carry a little light of their own: rosy at the foot, pale at the rim.
@if(LOAF)
fn own_light(q: vec3<f32>, id: u32, C: vec3<f32>, rim: f32) -> vec3<f32> {
    let h = clamp(q.y / pieces[id].form.z, 0.0, 1.0); let low = smoothstep(0.62, 0.0, h);
    return mix(C, vec3(1.0, 0.50, 0.78), 0.35 + 0.45 * low) * (0.055 + 0.62 * low * low) + mix(C, vec3(1.0, 0.86, 0.96), 0.65) * rim * (0.30 + 0.45 * low);
}
@if(!LOAF)
fn own_light(q: vec3<f32>, id: u32, C: vec3<f32>, rim: f32) -> vec3<f32> { return vec3(0.0); }
@if(LOAF)
fn facing_of(N: vec3<f32>) -> f32 { return smoothstep(0.0, 0.25, N.z); }
@if(!LOAF)
fn on_face(q: vec3<f32>, id: u32) -> vec2<f32> { let c = q - vec3(0.0, 0.36, 0.03); return vec2(c.x, dot(c, vec3(0.0, 0.56, -0.83))) / 1.28; }
@if(!LOAF)
fn facing_of(N: vec3<f32>) -> f32 { return smoothstep(0.0, 0.25, N.y); }
// p is measured from the eye, +x points to the cheek; sx undoes that for glints, which all look at the same lamp
fn eye(p: vec2<f32>, kind: f32, sx: f32) -> vec2<f32> {
    let g = vec2(p.x * sx, p.y);
    if kind < 0.5 { return vec2((length(p / vec2(0.037, 0.047)) - 1.0) * 0.039, min(length(g - vec2(-0.012, 0.018)) - 0.0130, length(g - vec2(0.012, -0.014)) - 0.006)); }
    if kind < 1.5 { return vec2(length(p) - 0.047, length(g - vec2(-0.006, 0.006)) - 0.0165); }        // wide button eye
    if kind < 2.5 { return vec2(arc(p - vec2(0.0, -0.012), 0.058, 0.046) - 0.0135, 1.0); }               // happy
    if kind < 3.5 { return vec2(arc(vec2(p.x, -p.y + 0.006), 0.060, 0.045) - 0.0110, 1.0); }             // asleep
    if kind < 4.5 { return vec2(min(max((length(p / vec2(0.038, 0.046)) - 1.0) * 0.040, p.y + 0.20 * p.x - 0.010), seg2(p, vec2(-0.046, 0.021), vec2(0.052, 0.001)) - 0.0085), length(g - vec2(-0.010, -0.006)) - 0.010); } // drowsy
    if kind < 5.5 {                                                                                      // big and sparkling, with lashes
        let lash = min(seg2(p, vec2(0.036, 0.034), vec2(0.066, 0.056)), seg2(p, vec2(0.042, 0.016), vec2(0.075, 0.026))) - 0.0065;
        return vec2(min((length(p / vec2(0.043, 0.054)) - 1.0) * 0.046, lash), min(length(g - vec2(-0.013, 0.021)) - 0.0165, min(length(g - vec2(0.015, -0.020)) - 0.0085, length(g - vec2(0.017, 0.012)) - 0.0045)));
    }
    if kind < 6.5 { return vec2(min(seg2(p, vec2(0.040, 0.034), vec2(-0.034, 0.0)), seg2(p, vec2(-0.034, 0.0), vec2(0.040, -0.034))) - 0.0115, 1.0); } // squeezed
    let u = p.x * 62.0; let c = cos(u);                                                                  // a sly wave
    return vec2(max(abs(p.y - 0.013 * sin(u)) / sqrt(1.0 + 0.65 * c * c) - 0.0110, abs(p.x) - 0.050), 1.0);
}
fn face(q: vec3<f32>, id: u32) -> Face {
    var f: Face; let look = pieces[id].look; let trim = pieces[id].trim; let mood = pieces[id].face.y;
    let p = on_face(q, id);
    let aa = max(fwidth(p.x), fwidth(p.y)) * 0.8 + 0.0015;
    if abs(p.x) > 0.36 || p.y > 0.16 || p.y < -0.16 { return f; }
    let m = vec2(abs(p.x), p.y); let sx = select(-1.0, 1.0, p.x > 0.0);
    var kind = select(look.y, look.x, p.x > 0.0);
    if mood > 2.5 { kind = 1.0; } else if mood > 1.5 { kind = 6.0; } else if mood > 0.5 && kind != 2.0 && kind != 7.0 { kind = 3.0; }
    let e = eye((m - trim.xy) / trim.z, kind, sx) * trim.z;
    let mk = select(look.z, 3.0, mood > 2.5);
    let nose = length((p - vec2(0.0, -0.026)) / vec2(1.5, 1.0)) - 0.0105;
    var mouth = arc(vec2(m.x - 0.027, -(p.y + 0.042)), 0.031, 0.027) - 0.0100; var pink = 1.0; var tooth = 1.0;
    if mk > 0.5 && mk < 1.5 { mouth = arc(vec2(p.x, -(p.y + 0.047)), 0.050, 0.038) - 0.0085; }
    else if mk > 1.5 && mk < 2.5 { let d = length((p - vec2(0.0, -0.045)) / vec2(1.0, 1.25)); mouth = max(d - 0.043, p.y + 0.045) - 0.004; pink = max(length(p - vec2(0.0, -0.098)) - 0.030, mouth + 0.006); }
    else if mk > 2.5 && mk < 3.5 { mouth = length((p - vec2(0.0, -0.066)) / vec2(1.0, 1.25)) - 0.0175; pink = length(p - vec2(0.0, -0.074)) - 0.009; }
    else if mk > 3.5 && mk < 4.5 { tooth = max(abs(p.x - 0.030) * 1.7 + (-0.055 - p.y), p.y + 0.058) - 0.014; }
    else if mk > 4.5 { pink = max(seg2(p, vec2(0.004, -0.066), vec2(0.004, -0.080)) - 0.0175, -mouth); }
    f.ink = 1.0 - smoothstep(-aa, aa, min(min(e.x, mouth), nose));
    f.pink = 1.0 - smoothstep(-aa, aa, pink);
    let wh = min(seg2(m, vec2(0.255, 0.005), vec2(0.33, 0.022)), seg2(m, vec2(0.255, -0.04), vec2(0.33, -0.045))) - 0.0082;
    f.white = 1.0 - smoothstep(-aa, aa, min(min(wh, e.y), tooth));
    let bl = (m - vec2(trim.x + 0.065, trim.y - 0.078)) / vec2(0.055, 0.034);
    f.blush = 0.62 * exp(-dot(bl, bl));
    return f;
}
// Coat markings: a deeper dye in the same jelly. rgb = what is left of the light, w = strength.
fn marking(q: vec3<f32>, id: u32) -> vec4<f32> {
    let kind = pieces[id].look.w; if kind < 0.5 { return vec4(1.0); }
    let p = on_face(q, id);
    if kind < 1.5 { // tabby: three strokes on the forehead, bands along the back
        let m = vec2(abs(p.x), p.y);
        var d = min(seg2(p, vec2(0.0, 0.120), vec2(0.0, 0.215)), seg2(m, vec2(0.056, 0.128), vec2(0.070, 0.200))) - 0.0125;
        if q.x > 0.40 {
            let sd = select(0.0, 1.0, q.z > 0.0); let u = (q.x - 0.50 + 0.10 * sd + 0.16 * abs(q.z)) / 0.265; let h = hash3(floor(u) * 3.1 + sd * 17.0);
            let w = 0.046 * smoothstep(0.03 + 0.09 * h.x, 0.34, abs(q.z)); // width grows from a point near the spine
            d = min(d, select(1.0, abs(fract(u) - 0.5 + 0.10 * (h.y - 0.5)) * 0.265 - w, w > 0.001 && q.x > 0.52));
        }
        return vec4(0.62, 0.36, 0.22, (1.0 - smoothstep(-0.012, 0.012, d)) * 0.80 * smoothstep(0.22, 0.42, q.y));
    }
    if kind < 2.5 { // calico patch over one eye
        let d = length((p - vec2(0.185, 0.090)) / vec2(0.150, 0.165)) - 1.0 + 0.16 * n3(q * 7.0);
        let e = length((q.xz - vec2(-0.12, 1.02)) / vec2(0.27, 0.22)) - 1.0 + 0.16 * n3(q * 6.0 + 4.0);
        return vec4(0.80, 0.44, 0.24, (1.0 - smoothstep(-0.10, 0.10, min(d, e))) * 0.72);
    }
    return vec4(1.0);
}

// Which way the body looks around a point, not exactly in it: a highlight flows over a crease instead of breaking there.
fn soft_grad(id: u32, p: vec3<f32>, wide: f32) -> vec3<f32> {
    let e = wide * min(pieces[id].info.z, 1.0); let k = vec2(1.0, -1.0);
    return normalize(k.xyy * slime_sd(id, p + k.xyy * e) + k.yyx * slime_sd(id, p + k.yyx * e) + k.yxy * slime_sd(id, p + k.yxy * e) + k.xxx * slime_sd(id, p + k.xxx * e));
}
// A tiny cat of the islands has the same bright foot as a big one, only smaller.
@if(LOAF)
fn low_of(y: f32, id: u32) -> f32 { let tall = pieces[id].form.z; return select(y, y * 1.1 / tall, tall < 0.3); }
@if(!LOAF)
fn low_of(y: f32, id: u32) -> f32 { return y; }
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    let id = mesh_functions::get_tag(in.instance_index);
    let P = in.world_position.xyz;
    let q = vec3(in.uv.x, in.uv_b.x, in.uv.y);
    let seed = pieces[id].info.w;
    let wq = q * 5.2 + seed; // slime is never perfectly even: a slow swell bends every highlight
    let swell = vec3(n3(wq), n3(wq + 9.1), n3(wq + 17.7));
    var skin = normalize(in.world_normal);
    // where the skin bends sharply, at an ear, the mesh is too coarse for a clean highlight
    let bend = smoothstep(0.045, 0.10, length(fwidth(in.world_normal)));
    if bend > 0.01 { skin = normalize(mix(skin, soft_grad(id, P, 0.075), bend)); }
    let N = normalize(skin + swell * 0.034);
    let V = normalize(vb::view.world_position.xyz - P);
    let NoV = clamp(dot(N, V), 0.0, 1.0);
    let sigma = sigma_of(id);
    let C = pieces[id].color.rgb;

    // 1. surface: only a thin diffuse skin, the PBR path supplies speculars, shadows and reflections
    var pbr = pbr_input_from_standard_material(in, front);
    pbr.material.specular_transmission = 0.0;
    pbr.material.base_color = vec4(C * 0.03, 1.0);
    pbr.N = N; pbr.world_normal = N; pbr.clearcoat_N = N;
    var col = apply_pbr_lighting(pbr).rgb;

    // 2. volume: refract into the body, walk the analytic field to the exit
    let T = refract(-V, N, 1.0 / 1.36);
    // the vertex already walked this ray: polish its answer instead of starting over
    var t = max(in.color.a, 0.03);
    for (var i = 0; i < 3; i++) { t = max(t - slime_sd(id, P + T * t) * 0.95, 0.02); }
    // light scattered inside is smooth, so it is gathered per vertex; only its fine wisps and the thin edges are per pixel
    let wisp = 0.86 + 0.26 * n3((q + T * t * 0.35) * vec3(4.2, 5.0, 4.2) + seed * 3.0);
    let fill = 1.0 - exp(-(t + 0.16) * 1.55); // thin parts scatter less but never go grey
    let glow = in.color.rgb * wisp * fill;
    let albedo = mix(C, vec3(1.0), 0.10);
    var body = glow * albedo * GLOW;

    // 3. what is behind, bent and coloured by the real thickness
    let ex = P + T * t;
    let clip = vb::view.clip_from_world * vec4(ex, 1.0);
    let uv = (clip.xy / clip.w) * vec2(0.5, -0.5) + 0.5;
    let spin = 6.2832 * fract(52.9829 * fract(dot(in.position.xy, vec2(0.06711, 0.00584))));
    var bg = vec3(0.0);
    for (var i = 0; i < LOOKS; i++) {
        let a = f32(i) * 2.399 + spin; let r = sqrt((f32(i) + 0.5) / f32(LOOKS)) * HAZE * (0.15 + t);
        bg += min(textureSampleLevel(vb::view_transmission_texture, vb::view_transmission_sampler, uv + vec2(cos(a), sin(a) * 1.7) * r, 0.0).rgb, vec3(1.6)); // no fireflies
    }
    body += bg / f32(LOOKS) * exp(-sigma * (t * 0.95 + 0.06)) * SEE;

    // 4. inner far wall catches the key light: the bright pocket opposite to the lamp
    let away = clamp(in.uv_b.y, 0.0, 1.0);
    let pocket = pow(away, 3.0) * 0.55 + pow(away, 14.0) * 1.5; // wide glow plus a caustic crescent
    body += key_rgb(id) * pocket * exp(-(sigma * 0.7 + 0.5) * t) * albedo * POCKET;

    let rim = pow(1.0 - NoV, 2.6); let foot = smoothstep(0.34, 0.02, low_of(q.y, id));
    body = max(mix(vec3(dot(body, vec3(0.2126, 0.7152, 0.0722))), body, 1.10), vec3(0.0)); // juicy, not milky
    body += mix(C, vec3(1.0, 0.88, 0.92), 0.10 + 0.42 * rim) * (CORE + EDGE * rim + FOOT * foot * (0.25 + 0.75 * rim)) + own_light(q, id, C, rim);

    // 5. trapped bubbles: they rise, sway and lag behind the body (moved on the CPU)
    let lum = mix(albedo, vec3(1.0), 0.45);
    for (var i = 0u; i < 10u; i++) {
        let bb = pieces[id].bub[i]; if bb.w < 0.002 { continue; }
        let oc = P - bb.xyz; let bq = dot(oc, T); let disc = bq * bq - dot(oc, oc) + bb.w * bb.w;
        if disc > 0.0 && bq < 0.0 && -bq < t {
            let bn = (oc + T * (-bq - sqrt(disc))) / bb.w; let edge = 1.0 - abs(dot(bn, T));
            let ring = smoothstep(0.30, 0.92, edge); let cres = max(dot(bn, -key_dir(id)), 0.0);
            let hl = pow(max(dot(bn, normalize(key_dir(id) - T)), 0.0), 36.0);
            let fade = exp(-sigma * -bq * 0.6) * smoothstep(0.0, 0.18, disc / (bb.w * bb.w));
            body += fade * (body * (0.20 - 0.42 * ring * (1.0 - cres)) + lum * (ring * (0.55 + 1.45 * cres) + hl * 1.8));
        }
    }
    let kindm = pieces[id].look.w;
    if kindm > 2.5 { // glitter hanging in the jelly
        for (var i = 1.0; i < 3.0; i += 1.0) {
            let g = (q + (P + T * (0.10 * i) - P)) / 0.105 + i * 3.7; let gi = floor(g); let h = hash3(dot(gi, vec3(1.0, 57.0, 113.0)));
            let d = length(fract(g) - 0.25 - 0.5 * h) * 0.105; let tw = pow(0.5 + 0.5 * sin(pieces[id].face.z * (0.8 + 1.6 * h.y) + h.x * 40.0), 4.0);
            body += lum * (1.0 - smoothstep(0.003, 0.0095, d)) * step(0.35, h.z) * (0.25 + 2.2 * tw) * step(0.10 * i, t);
        }
    }
    let mk = marking(q, id);
    body *= mix(vec3(1.0), mk.rgb, mk.w);

    // inner ears: warm pink under the skin
    let eq = vec3(abs(q.x), q.y, q.z);
    let er = ear_at(id, q.x, 0.0); let ea = mix(er.a, er.b, 0.30) + vec3(0.0, 0.05, 0.08); let eb = mix(er.a, er.b, 0.92) + vec3(0.0, 0.02, 0.04);
    let et = clamp(dot(eq - ea, eb - ea) / dot(eb - ea, eb - ea), 0.0, 1.0);
    let ed = length((eq - ea - (eb - ea) * et) * vec3(1.0, 0.6, 0.6)) - mix(er.r1 * 0.50, er.r2 * 0.48, et);
    let ear = (1.0 - smoothstep(-0.012, 0.022, ed)) * smoothstep(0.05, 0.45, dot(normalize(in.world_normal), vec3(0.0, 0.42, 0.90))) * inner_ear(er.b.z);
    body = mix(body, body * vec3(1.05, 0.62, 0.66) + vec3(0.16, 0.035, 0.045), ear * 0.75 * ears_seen(id));

    // 6. face: pigment just under the skin, so highlights slide over it
    let f = face(q, id);
    let facing = facing_of(N);
    body = mix(body, body * vec3(1.12, 0.62, 0.66) + vec3(0.10, 0.01, 0.02), f.blush * facing);
    body = mix(body, vec3(0.020, 0.012, 0.022), f.ink * facing * 0.96);
    body = mix(body, vec3(0.95, 0.26, 0.24), f.pink * facing * 0.90);
    body = mix(body, vec3(1.15, 1.08, 1.0), f.white * facing * 0.90);

    let R = reflect(-V, N);
    let lx = normalize(cross(key_dir(id), vec3(0.0, 1.0, 0.0))); let ly = cross(lx, key_dir(id)); let lz = dot(R, key_dir(id));
    let lp = vec2(dot(R, lx), dot(R, ly)) / max(lz, 0.05);
    let sh = lp / vec2(0.21, 0.40); let sh2 = sh * sh;
    let shade = smoothstep(1.12, 0.78, sqrt(length(sh2))) * step(0.05, lz);
    // highlights step back from the face, so it stays easy to read
    let fp = on_face(q, id);
    let clear = 1.0 - 0.78 * smoothstep(1.30, 0.70, length((fp - vec2(0.0, -0.01)) / vec2(0.29, 0.13)));
    col = (col + vec3(1.0, 0.93, 0.90) * shade * 0.55) * clear;

    col *= 1.0 - 0.80 * max(f.ink, f.pink) * facing;
    let fres = 0.03 + 0.97 * pow(1.0 - NoV, 5.0);
    col = col + body * (1.0 - fres * 0.8);
    let wrap = clamp(dot(N, key_dir(id)) * 0.6 + 0.4, 0.0, 1.0);
    col += mix(albedo, vec3(1.0, 0.86, 0.70), 0.25) * pow(1.0 - NoV, 2.2) * (WIN_RGB * 0.20 + key_rgb(id) * (0.05 + 0.22 * wrap * wrap));
    col = clamp(col, vec3(0.0), vec3(24.0));
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, vec4(col, 1.0));
    return out;
}
