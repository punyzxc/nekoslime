import bevy_ui_render::ui_vertex_output::UiVertexOutput;
struct Glass { tint: vec4<f32>, p: vec4<f32>, screen: vec4<f32> } // p: radius, blur, bend, icon; screen: size, scale of the interface, blur on
@group(1) @binding(0) var<uniform> g: Glass;
@group(1) @binding(1) var scene: texture_2d<f32>;
@group(1) @binding(2) var samp: sampler;
fn rbox(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 { let q = abs(p) - b + r; return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r; }
fn sg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 { let h = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0); return length(p - a - (b - a) * h); }
fn arc_sd(p: vec2<f32>, r: f32, a0: f32, a1: f32) -> f32 { // angles clockwise on screen
    let m = (a0 + a1) * 0.5; let h = (a1 - a0) * 0.5; let c = vec2(cos(m), sin(m));
    if acos(clamp(dot(normalize(p + 1e-5), c), -1.0, 1.0)) < h { return abs(length(p) - r); }
    return min(length(p - r * vec2(cos(a0), sin(a0))), length(p - r * vec2(cos(a1), sin(a1))));
}
fn cross2(a: vec2<f32>, b: vec2<f32>) -> f32 { return a.x * b.y - a.y * b.x; }
fn tri(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> f32 { // signed distance to a triangle
    let s = sign(cross2(b - a, c - a));
    let ins = s * cross2(b - a, p - a) > 0.0 && s * cross2(c - b, p - b) > 0.0 && s * cross2(a - c, p - c) > 0.0;
    return min(sg(p, a, b), min(sg(p, b, c), sg(p, c, a))) * select(1.0, -1.0, ins);
}
// Thin line icons, p in a 20 unit box centred at 0.
fn icon(i: i32, p: vec2<f32>, aa: f32) -> vec4<f32> {
    var ivory = g.tint.rgb; var d = 1e3; let w = 0.85;
    if i == 1 { d = min(sg(p, vec2(-2.2, -3.6), vec2(-2.2, 3.6)), sg(p, vec2(2.2, -3.6), vec2(2.2, 3.6))) - 1.0; }
    if i == 2 { d = min(arc_sd(p, 6.4, -4.4, 0.35), min(sg(p, vec2(6.0, 2.2), vec2(8.6, -0.6)), sg(p, vec2(6.0, 2.2), vec2(2.9, 0.4)))) - w; }
    if i == 3 { let q = p - vec2(0.6, 1.6); d = min(min(arc_sd(q, 5.0, -1.571, 1.571), min(sg(q, vec2(0.0, -5.0), vec2(-7.4, -5.0)), sg(q, vec2(0.0, 5.0), vec2(-4.4, 5.0)))), min(sg(q, vec2(-7.4, -5.0), vec2(-4.2, -8.0)), sg(q, vec2(-7.4, -5.0), vec2(-4.2, -2.0)))) - w; }
    if i == 4 { d = min(arc_sd(p - vec2(0.0, -1.8), 5.4, -3.85, 0.71), min(min(sg(p, vec2(-4.0, 1.8), vec2(-2.6, 5.0)), sg(p, vec2(4.0, 1.8), vec2(2.6, 5.0))), min(sg(p, vec2(-2.6, 5.0), vec2(2.6, 5.0)), sg(p, vec2(-1.6, 8.0), vec2(1.6, 8.0))))) - w; }
    if i == 5 { d = min(abs(rbox(p, vec2(7.4, 7.4), 2.4)), min(sg(p, vec2(0.0, -7.0), vec2(0.0, 7.0)), sg(p, vec2(-7.0, 0.0), vec2(7.0, 0.0)))) - w * 0.85; }
    if i == 6 || i == 7 { let q = vec2(p.x * select(1.0, -1.0, i == 7), abs(p.y)); d = sg(q, vec2(-2.6, 0.0), vec2(2.4, 5.0)) - w; }
    if i == 8 { d = max(-p.x - 4.4, p.x * 0.5 + abs(p.y) * 0.866 - 3.6) - 1.6; }
    if i == 9 { let a = abs(fract(atan2(p.y, p.x) * 8.0 / 6.28319 + 0.5) - 0.5) * 6.28319 / 8.0; let q = length(p) * vec2(cos(a), sin(a)); d = min(abs(length(p) - 3.7), sg(q, vec2(6.6, 0.0), vec2(8.4, 0.0))) - w; }
    if i == 10 { let q = p + vec2(0.6, -0.4); d = abs(max(length(q) - 7.0, 6.0 - length(q - vec2(3.6, -3.0)))) - w * 0.9; }
    if i == 11 { // five petals
        let a = atan2(p.x, -p.y) / 6.28319 * 5.0 + 0.5; let k = floor(a); let t = (k * 6.28319) / 5.0; let q = p - vec2(sin(t), -cos(t)) * 5.0;
        let u = vec2(q.x * cos(t) + q.y * sin(t), q.y * cos(t) - q.x * sin(t)); d = (length(u / vec2(3.0, 3.7)) - 1.0) * 3.0;
        ivory = mix(vec3(1.0, 0.66, 0.46), vec3(0.80, 0.50, 1.0), 0.5 + 0.5 * cos(t - 0.9)) * mix(0.62, 1.0, smoothstep(0.1, 0.5, g.tint.g)); // deeper on clear glass
    }
    if i == 12 { // a gear with round teeth
        let a = abs(fract(atan2(p.y, p.x) * 8.0 / 6.28319) - 0.5) * 6.28319 / 8.0; let q = length(p) * vec2(cos(a), sin(a));
        d = min(abs(length(p) - 5.6), sg(q, vec2(6.2, 0.0), vec2(7.6, 0.0)) - 0.5) - w; d = min(d, abs(length(p) - 2.2) - w * 0.9);
    }
    if i == 13 { // a door and an arrow that leaves
        d = min(min(sg(p, vec2(-6.8, -7.0), vec2(-6.8, 7.0)), min(sg(p, vec2(-6.8, -7.0), vec2(0.4, -7.0)), sg(p, vec2(-6.8, 7.0), vec2(0.4, 7.0)))), min(sg(p, vec2(-1.6, 0.0), vec2(7.0, 0.0)), sg(vec2(p.x, abs(p.y)), vec2(7.0, 0.0), vec2(3.6, 3.4)))) - w;
    }
    if i == 14 || i == 15 { // a plump star, full or only its outline
        let a = (fract(atan2(p.x, -p.y) / 6.28319 * 5.0 + 0.5) - 0.5) * 6.28319 / 5.0; let q = length(p) * vec2(sin(abs(a)), cos(a));
        d = dot(q - vec2(0.0, 6.6), normalize(vec2(0.80, 0.60))) * 0.92 - 1.5;
        if i == 14 { let up = smoothstep(5.0, -6.0, p.y); ivory = mix(mix(vec3(0.86, 0.36, 0.05), vec3(0.96, 0.52, 0.10), up), mix(vec3(1.0, 0.72, 0.30), vec3(1.0, 0.86, 0.56), up), smoothstep(0.1, 0.5, g.tint.g)); } // deeper on clear glass
        else { d = abs(d + 0.7) - w * 0.8; }
    }
    if i == 16 { // a house on an island
        let q = vec2(abs(p.x), p.y); d = min(min(sg(q, vec2(0.0, 1.6), vec2(8.0, 1.6)), sg(q, vec2(8.0, 1.6), vec2(3.6, 5.4))), sg(q, vec2(3.6, 5.4), vec2(0.0, 8.2)));
        d = min(d, min(sg(q, vec2(0.0, -8.0), vec2(4.6, -4.0)), sg(q, vec2(3.4, -4.4), vec2(3.4, 1.6)))) - w;
    }
    if i == 17 { // a lock
        let q = vec2(abs(p.x), p.y); d = min(min(abs(rbox(p - vec2(0.0, 3.0), vec2(6.2, 4.8), 2.0)), min(arc_sd(p - vec2(0.0, -4.0), 3.5, -3.1416, 0.0), sg(q, vec2(3.5, -4.0), vec2(3.5, -2.0)))), sg(p, vec2(0.0, 2.2), vec2(0.0, 3.8))) - w;
    }
    if i == 18 { // the head of a cat
        let q = vec2(abs(p.x), p.y); let head = (length((p - vec2(0.0, 1.7)) / vec2(7.8, 6.1)) - 1.0) * 6.6;
        let ear = tri(q, vec2(2.0, -2.6), vec2(6.4, -7.2), vec2(7.2, 0.4)) - 0.9; let k = max(1.6 - abs(head - ear), 0.0);
        d = min(abs(min(head, ear) - k * k / 6.4) - w, min(length((q - vec2(3.0, 1.4)) / vec2(1.0, 1.35)) - 1.0, sg(q, vec2(0.0, 4.0), vec2(0.9, 4.6)) - 0.55));
    }
    if i == 19 || i == 20 { // a heart, full or only its outline
        let q = vec2(abs(p.x), 5.4 - p.y) / 11.6; var h = 0.0;
        if q.x + q.y > 1.0 { h = length(q - vec2(0.25, 0.75)) - 0.35355; } else { let m = q - 0.5 * max(q.x + q.y, 0.0); h = sqrt(min(dot(q - vec2(0.0, 1.0), q - vec2(0.0, 1.0)), dot(m, m))) * sign(q.x - q.y); }
        d = h * 11.6 - 1.1;
        if i == 19 { ivory = mix(mix(vec3(0.72, 0.10, 0.26), vec3(0.90, 0.24, 0.38), smoothstep(5.0, -6.0, p.y)), mix(vec3(1.0, 0.36, 0.50), vec3(1.0, 0.62, 0.68), smoothstep(5.0, -6.0, p.y)), smoothstep(0.1, 0.5, g.tint.g)); } // deeper on clear glass
        else { d = abs(d + 0.6) - w; }
    }
    if i == 21 { // a pencil
        let u = vec2(p.x - p.y, p.x + p.y) * 0.7071; // u.x along the pencil, up to the right
        d = min(min(sg(vec2(u.x, abs(u.y)), vec2(-3.4, 2.4), vec2(6.8, 2.4)), sg(vec2(u.x, abs(u.y)), vec2(6.8, 2.4), vec2(6.8, 0.0))), min(sg(vec2(u.x, abs(u.y)), vec2(-3.4, 2.4), vec2(-8.0, 0.0)), sg(vec2(u.x, abs(u.y)), vec2(3.6, 2.4), vec2(3.6, 0.0)))) - w * 0.9;
    }
    return vec4(ivory, (1.0 - smoothstep(-aa, aa, d)) * select(select(0.96, 0.40, i == 15), 0.62, i == 17));
}
@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    if g.p.w > 0.5 { let s = 20.0 / in.size.y; return icon(i32(g.p.w + 0.5), (in.uv - 0.5) * in.size * s, 0.7 * s); }
    let p = (in.uv - 0.5) * in.size; let b = in.size * 0.5; let ui = g.screen.z; let r = min(g.p.x * ui, min(b.x, b.y));
    let d = rbox(p, b, r); let cov = 1.0 - smoothstep(-0.75, 0.75, d);
    if cov <= 0.0 { return vec4(0.0); }
    let e = 0.75;
    let n = normalize(vec2(rbox(p + vec2(e, 0.0), b, r) - rbox(p - vec2(e, 0.0), b, r), rbox(p + vec2(0.0, e), b, r) - rbox(p - vec2(0.0, e), b, r)) + 1e-5);
    let w = 9.0 * ui; let k = clamp(1.0 + d / w, 0.0, 1.0); let lens = k * k * k; // convex rim
    let base = in.position.xy - n * lens * g.p.z * ui;
    var c = vec3(0.0); var ws = 0.0; let blur = g.screen.w > 0.5;
    for (var i = 0; i < select(1, 40, blur); i++) {
        let a = f32(i) * 2.39996; let q = (f32(i) + 0.5) / 40.0; let rr = sqrt(q) * g.p.y * ui * (1.0 - 0.7 * lens); let ww = exp(-q * 1.6);
        c += textureSampleLevel(scene, samp, (base + vec2(cos(a), sin(a)) * rr) / g.screen.xy, 0.0).rgb * ww; ws += ww;
    }
    c /= ws;
    let l = dot(c, vec3(0.2126, 0.7152, 0.0722));
    c = mix(vec3(l), c, 1.18);
    c = mix(c, g.tint.rgb, select(0.86, g.tint.a, blur)); // without the blur the pane is darker, so the text stays easy to read
    let light = normalize(vec2(-0.55, -0.83));
    let edge = smoothstep(-2.2, -0.9, d) * (1.0 - smoothstep(-0.4, 0.6, d));
    let dirl = dot(n, light);
    c += edge * (0.07 + 0.46 * pow(max(dirl, 0.0), 1.6) + 0.20 * pow(max(-dirl, 0.0), 2.5)) * vec3(1.0, 0.90, 0.95);
    c += lens * 0.035 * (1.0 + dirl);
    c += (0.055 * exp(d / (7.0 * ui)) + 0.05 * smoothstep(0.1, 1.0, in.uv.y) * step(26.5, g.p.x) * step(g.p.x, 27.5)) * vec3(1.0, 0.60, 0.88); // a warm breath along the rim, the main button glows from below
    return vec4(c, cov);
}
