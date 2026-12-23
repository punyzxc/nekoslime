// Analytic slime field shared by the jelly and by every surface that receives its light.
struct Piece {
    nodes: array<vec4<f32>, 9>, // world xyz, w = vertical squash (1 = rest)
    aux: array<vec4<f32>, 9>,   // xy = lean of the top, z = girth, w = liveliness of the surface
    rest: array<vec4<f32>, 9>,  // w = how much a squashed foot may spread before it meets a neighbour
    segs: array<vec4<f32>, 8>,  // i, j, corner smoothing; portrait cats have no links and keep here the direction and the colour of their light
    tans: array<vec4<f32>, 16>, // curve tangents at both ends of every link
    color: vec4<f32>,           // linear rgb, density
    face: vec4<f32>,            // angle left to turn, mood, time, top view 0..1
    info: vec4<f32>,            // node count, seg count (portrait cats: size against the mesh), bound radius, seed
    ears: array<vec4<f32>, 3>,  // half spacing + foot radius; right and left tip xyz + tip radius
    look: vec4<f32>,            // right eye, left eye, mouth, marking
    trim: vec4<f32>,            // eye spacing, height, size, pace of this body
    bub: array<vec4<f32>, 10>,  // bubbles: world xyz, radius
    form: vec4<f32>,            // portrait cats only: half width, half depth, height, size of the face
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<storage, read> pieces: array<Piece>;

const KEY_DIR: vec3<f32> = vec3(-0.5150, 0.7070, -0.4845);
const HEAD: u32 = 0u;                                       // the head is always the first node
const WALL: vec3<f32> = vec3(2.02, 2.32, 0.36);            // the box: inner face, outer face, top
const CLOTH: f32 = -0.42;                                  // height of the table cloth
const WIN_DIR: vec3<f32> = vec3(0.6623, 0.5298, -0.5298);

fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0001 { return min(a, b); }
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}
// Half way between a circle and a squircle: the ends fill their cells like dough in a tin.
fn across(v: vec2<f32>) -> f32 { let q = v * v; return 0.5 * (sqrt(q.x + q.y) + sqrt(length(q))); }
fn profile(d: f32, y: f32) -> f32 {
    let v = y - 0.30; let a = d / 0.455;
    if v > 0.0 { let b = v / 0.40; return (sqrt(a * a + b * b) - 1.0) * 0.34; }
    let b = v / 0.30; let a2 = a * a; let b2 = b * b;
    return (sqrt(sqrt(a2 * a2 + b2 * b2)) - 1.0) * 0.34;
}
// A smooth tube between two nodes: the axis is a cubic curve, every other parameter eases, so nothing ever creases.
fn link_sd(p: vec3<f32>, a: vec4<f32>, b: vec4<f32>, xa: vec4<f32>, xb: vec4<f32>, ta: vec3<f32>, tb: vec3<f32>, foot: vec2<f32>) -> vec3<f32> {
    let ab = b.xz - a.xz; let il = 1.0 / max(dot(ab, ab), 1e-5);
    var t = clamp(dot(p.xz - a.xz, ab) * il, 0.0, 1.0);
    var s = t * t * (3.0 - 2.0 * t);
    let h = clamp((p.y - mix(a.y, b.y, s)) / (0.70 * mix(a.w, b.w, s)), 0.0, 1.3);
    let q = p.xz - mix(xa.xy, xb.xy, s) * h * h;
    t = clamp(dot(q - a.xz, ab) * il, 0.0, 1.0);
    let t2 = t * t; let t3 = t2 * t; s = 3.0 * t2 - 2.0 * t3;
    let c = a.xyz * (1.0 - s) + b.xyz * s + ta * (t3 - 2.0 * t2 + t) + tb * (t3 - t2);
    let sq = mix(a.w, b.w, s);
    let g = mix(xa.z, xb.z, s) * (1.0 + (1.0 - sq) * mix(foot.x, foot.y, s) * (0.55 - h)); // squashed slime spreads at the bottom first
    return vec3(profile(across(q - c.xz) / g, (p.y - c.y) / sq), c.xz);
}
// Slow idle swell plus a quick shiver that dies out after a touch.
fn ripple(id: u32, p: vec3<f32>) -> f32 {
    let q = p - pieces[id].nodes[HEAD].xyz; let t = pieces[id].face.z + pieces[id].info.w;
    let slow = sin(q.x * 5.3 + t * 1.3) * sin(q.z * 4.7 - t * 1.1) + 0.5 * sin(q.y * 6.0 + q.z * 3.0 + t * 1.7);
    let w = t * pieces[id].trim.w; // the shiver keeps the pace of its body
    let fast = sin(q.x * 5.1 + q.y * 1.6 - w * 7.4) * cos(q.z * 4.4 + w * 5.8) + 0.5 * sin(q.y * 6.0 - q.z * 3.2 - w * 8.3);
    return slow * 0.0045 + fast * 0.020 * pieces[id].aux[HEAD].w;
}
fn join(f: vec3<f32>, a: vec3<f32>, k: f32, j: vec2<f32>) -> vec3<f32> { // fillet on the inner side of a corner only
    let u = smoothstep(0.0, 0.22, min(length(f.yz - j), length(a.yz - j)));
    return vec3(smin(f.x, a.x, k * u), select(f.yz, a.yz, a.x < f.x));
}
// A portrait cat (`LOAF`) is one big bun: the same jelly and the same motion, only the outline differs. The same formula is in `loaf.rs`.
const LOW: f32 = 0.45; // the widest place, as a part of the height
fn bun(q: vec3<f32>, r: vec3<f32>) -> f32 {
    let a2 = q.x * q.x / (r.x * r.x) + q.z * q.z / (r.y * r.y);
    let g2 = q.x * q.x / (r.x * r.x * r.x * r.x) + q.z * q.z / (r.y * r.y * r.y * r.y);
    let v = q.y - r.z * LOW; let h = r.z * select(LOW, 1.0 - LOW, v > 0.0); let b2 = v * v / (h * h);
    var k = sqrt(a2 + b2); var g = sqrt(g2 + b2 / (h * h));
    if v <= 0.0 { // a flatter foot
        k = sqrt(sqrt(a2 * a2 + b2 * b2)); let k3 = max(k * k * k, 1e-8);
        g = length(vec2(a2 * sqrt(g2), b2 * sqrt(b2) / h)) / k3;
    } else { g = g / max(k, 1e-3); }
    let d = (k - 1.0) / max(g, 1e-3);
    return max(d, (k - 1.0) * r.z * LOW - 0.02);
}
// From the world into the resting body of a portrait cat, foot at the origin.
fn into(id: u32, p: vec3<f32>) -> vec3<f32> {
    let n = pieces[id].nodes[0]; let x = pieces[id].aux[0]; let u = p - n.xyz; let a = pieces[id].face.x; let cs = cos(a); let sn = sin(a);
    var q = vec3(u.x * cs + u.y * sn, (u.y * cs - u.x * sn) / n.w, u.z);
    let k = clamp(q.y / pieces[id].form.z, 0.0, 1.3); let g = x.z * (1.0 + (1.0 - n.w) * pieces[id].rest[0].w * (0.55 - k));
    return vec3((q.x - x.x * k * k) / g, q.y, (q.z - x.y * k * k) / g);
}
@if(LOAF)
fn body_sd(id: u32, p: vec3<f32>) -> f32 { return bun(into(id, p), pieces[id].form.xyz); }
@if(!LOAF)
fn body_sd(id: u32, p: vec3<f32>) -> f32 {
    let ns = u32(pieces[id].info.y);
    if ns == 0u { return link_sd(p, pieces[id].nodes[0], pieces[id].nodes[0], pieces[id].aux[0], pieces[id].aux[0], vec3(0.0), vec3(0.0), vec2(pieces[id].rest[0].w)).x; }
    var f = vec3(1e5, 0.0, 0.0); var arm = f; var ka = 0.0; var jt = vec2(0.0);
    for (var i = 0u; i < ns; i++) {
        let sg = pieces[id].segs[i]; let a = u32(sg.x); let b = u32(sg.y);
        if sg.z > 0.0 { f = join(f, arm, ka, jt); arm = vec3(1e5, 0.0, 0.0); ka = sg.z; jt = pieces[id].nodes[a].xz; }
        let l = link_sd(p, pieces[id].nodes[a], pieces[id].nodes[b], pieces[id].aux[a], pieces[id].aux[b], pieces[id].tans[2u * i].xyz, pieces[id].tans[2u * i + 1u].xyz, vec2(pieces[id].rest[a].w, pieces[id].rest[b].w));
        if l.x < arm.x { arm = l; }
    }
    return join(f, arm, ka, jt).x;
}
fn round_cone(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r1: f32, r2: f32) -> f32 {
    let ba = b - a; let l2 = dot(ba, ba); let rr = r1 - r2; let a2 = l2 - rr * rr; let il2 = 1.0 / l2;
    let pa = p - a; let y = dot(pa, ba); let z = y - l2; let xv = pa * l2 - ba * y; let x2 = dot(xv, xv);
    let y2 = y * y * l2; let z2 = z * z * l2; let k = sign(rr) * rr * rr * x2;
    if sign(z) * a2 * z2 > k { return sqrt(x2 + z2) * il2 - r2; }
    if sign(y) * a2 * y2 < k { return sqrt(x2 + y2) * il2 - r1; }
    return (sqrt(x2 * a2 * il2) + y * rr) * il2 - r1;
}
// Ears stand up in the 3D view and lie back in the top view, so they always read as ears.
struct Ear { a: vec3<f32>, b: vec3<f32>, r1: f32, r2: f32 }
@if(LOAF)
fn ear_of(id: u32, side: f32, top: f32) -> Ear { let e = pieces[id].ears[0]; let t = pieces[id].ears[1]; return Ear(vec3(e.x, e.z, e.w), t.xyz, e.y, t.w); }
// While the cat turns, its ears melt into the head and grow again: 1 = whole, 0 = gone.
fn ears_out(id: u32) -> f32 { return smoothstep(0.62, 0.16, abs(pieces[id].face.x)); }
@if(!LOAF)
fn ear_at(id: u32, side: f32, top: f32) -> Ear {
    let e = pieces[id].ears[0]; let t = pieces[id].ears[select(2u, 1u, side > 0.0)];
    let k = clamp((t.y - 0.46) / 0.19, 0.0, 1.15) * top;
    return Ear(vec3(e.x, 0.46, -0.205) + vec3(0.030, -0.06, -0.095) * top, t.xyz + vec3(0.045, -0.195, -0.140) * k, e.y, t.w);
}
@if(LOAF)
fn ear_at(id: u32, side: f32, top: f32) -> Ear { return ear_of(id, side, top); }
@if(!LOAF)
fn ear_of(id: u32, side: f32, top: f32) -> Ear {
    let ear = ear_at(id, side, top); let g = ears_out(id); let deep = vec3(-0.06, -0.20, 0.09) * (1.0 - g);
    return Ear(ear.a + deep, mix(ear.a, ear.b, 0.25 + 0.75 * g) + deep, ear.r1, ear.r2);
}
@if(LOAF)
fn slime_sd(id: u32, p: vec3<f32>) -> f32 {
    var q = into(id, p); let r = pieces[id].form; let f = bun(q, r.xyz) - ripple(id, p);
    if q.y < r.z * 0.35 { return f; }
    let ear = ear_of(id, 1.0, 0.0); q.x = abs(q.x);
    return smin(f, round_cone(q, ear.a, ear.b, ear.r1, ear.r2), 0.055 * r.w);
}
@if(!LOAF)
fn slime_sd(id: u32, p: vec3<f32>) -> f32 {
    let f = body_sd(id, p) - ripple(id, p);
    let hi = HEAD;
    let h = pieces[id].nodes[hi]; let x = pieces[id].aux[hi];
    var q = p - h.xyz; q.y /= h.w;
    if dot(q, q) > 1.2 || q.y < 0.12 { return f; }
    let k = q.y / 0.70;
    q.x = (q.x - x.x * k * k) / x.z;
    let ear = ear_of(id, q.x, pieces[id].face.w); q.x = abs(q.x); q.z = (q.z - x.y * k * k) / x.z;
    return smin(f, round_cone(q, ear.a, ear.b, ear.r1, ear.r2), 0.070);
}
fn sigma_of(id: u32) -> vec3<f32> {
    let c = pieces[id].color;
    return -log(clamp(c.rgb, vec3(0.02), vec3(0.97))) * c.w;
}
// Distance to the surface travelling inside the body along l.
fn escape(id: u32, p: vec3<f32>, l: vec3<f32>) -> f32 {
    var t = 0.0;
    for (var i = 0; i < 4; i++) {
        let d = -body_sd(id, p + l * t);
        if d < 0.01 { break; }
        t += max(d, 0.03);
    }
    return t;
}
// The plane the light map is made for: the floor inside the box, the cloth around it.
fn ground(p: vec2<f32>) -> f32 { return select(CLOTH, -0.07, max(abs(p.x), abs(p.y)) < 2.33); }
struct Received { light: vec3<f32>, ao: f32, bleed: vec3<f32> }
fn field_grad(id: u32, p: vec3<f32>) -> vec4<f32> { // xyz gradient, w distance: 4 samples in all
    let e = 0.006; let k = vec2(1.0, -1.0);
    let a = slime_sd(id, p + k.xyy * e); let b = slime_sd(id, p + k.yyx * e); let c = slime_sd(id, p + k.yxy * e); let d = slime_sd(id, p + k.xxx * e);
    return vec4((k.xyy * a + k.yyx * b + k.yxy * c + k.xxx * d) / (4.0 * e), (a + b + c + d) * 0.25);
}
// The wooden walls: 2.02 inside, 2.32 outside, 0.36 high. 1 = the lamp cannot see p.
fn behind_wall(p: vec3<f32>) -> f32 {
    var b = 0.0; let out = max(abs(p.x), abs(p.z)) > 2.17; let face = select(2.02, 2.32, out);
    if out && max(abs(p.x), abs(p.z)) < 2.34 { return 1.0; } // under the wall itself: the map is read with blending, so these texels must stay dark too
    for (var i = 0; i < 4; i++) {
        let ax = i / 2; let w = select(-face, face, i % 2 == 1);
        let t = (w - p[ax * 2]) / KEY_DIR[ax * 2]; if t <= 0.0 { continue; }
        let q = p + KEY_DIR * t; if abs(q[2 - ax * 2]) > 2.32 { continue; }
        b = max(b, 1.0 - smoothstep(0.30, 0.42, q.y));
    }
    return b;
}
fn receive(p: vec3<f32>) -> Received {
    var r: Received; r.light = vec3(1.0); r.ao = 1.0; r.bleed = vec3(0.0);
    let n = arrayLength(&pieces);
    for (var id = 0u; id < n; id++) {
        let c = pieces[id].nodes[u32(pieces[id].info.x * 0.5)].xyz; let br = pieces[id].info.z;
        let oc = c + vec3(0.0, 0.33, 0.0) - p; let al = dot(oc, KEY_DIR);
        let lit = al > -br && dot(oc, oc) - al * al < (br + 0.22) * (br + 0.22); // light ray passes near this cat
        // glow and contact shade do not cross a wall unless the cat is held above it
        let p_in = 1.0 - smoothstep(2.02, 2.24, max(abs(p.x), abs(p.z))); let c_in = step(max(abs(c.x), abs(c.z)), 2.17);
        let open = mix(mix(1.0 - p_in, p_in, c_in), 1.0, smoothstep(0.20, 0.50, c.y));
        let near = open > 0.01 && dot(oc.xz, oc.xz) < (br + 0.50) * (br + 0.50) && c.y < 0.6;
        if !lit && !near { continue; }
        let sigma = sigma_of(id);
        var len = 0.0; let ds = 0.18;
        if lit { for (var i = 0; i < 9; i++) { // coloured optical depth along the key light
            let t = (f32(i) + 0.5) * ds; let soft = 0.035 + t * 0.13;
            len += ds * (1.0 - smoothstep(-soft, soft, body_sd(id, p + KEY_DIR * t)));
        } }
        let tr = exp(-sigma * len * 0.85) * 0.90 + 0.02;
        let focus = 1.0 + 1.1 * smoothstep(0.10, 0.45, len) * (1.0 - 0.45 * smoothstep(0.6, 1.3, len)); // the body is a lens
        r.light *= mix(vec3(1.0), tr * focus, smoothstep(0.0, 0.16, len));
        if !near { continue; }
        let sd0 = body_sd(id, p + vec3(0.0, 0.02, 0.0));
        r.ao *= mix(1.0, mix(1.0, mix(0.46, 1.0, smoothstep(0.0, 0.26, sd0)), smoothstep(-0.10, 0.0, sd0)), open);
        r.bleed += pieces[id].color.rgb * exp(-max(sd0, 0.0) * 3.2) * 0.42 * open;
    }
    return r;
}
