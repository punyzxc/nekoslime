// A cat cut out of shiny paper: a white edge around it and a small shadow under it.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;
struct Sticker { place: vec4<f32>, cut: vec4<f32>, form: vec4<f32> } // place: where the cat is in the picture; form: air around it, width of the edge (parts of the width), height / width
@group(1) @binding(0) var<uniform> look: Sticker;
@group(1) @binding(1) var picture: texture_2d<f32>;
@group(1) @binding(2) var samp: sampler;
fn cat(q: vec2<f32>) -> vec4<f32> {
    let inside = all(q > vec2(0.004)) && all(q < vec2(0.996));
    return textureSampleLevel(picture, samp, look.place.xy + clamp(q, vec2(0.0), vec2(1.0)) * look.place.zw, 0.0) * select(0.0, 1.0, inside);
}
fn around(q: vec2<f32>, r: f32) -> f32 { // how much of the cat is within the reach of a round brush
    var a = 0.0; let wide = vec2(1.0, 1.0 / look.form.z);
    for (var i = 0; i < 24; i++) { let t = f32(i) * 0.261799; a = max(a, cat(q + vec2(cos(t), sin(t)) * wide * r).a); }
    for (var i = 0; i < 8; i++) { let t = f32(i) * 0.785398; a = max(a, cat(q + vec2(cos(t), sin(t)) * wide * r * 0.5).a); }
    return a;
}
// The same with a soft border: three brushes, each half a pixel bigger than the last one, so the line has no steps.
fn smooth_edge(q: vec2<f32>, r: f32, px: f32) -> f32 { return (around(q, r - 0.6 * px) + around(q, r) + around(q, r + 0.6 * px)) / 3.0; }
@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let air = look.form.x; let q = in.uv * (1.0 + 2.0 * air) - air; let r = look.form.y;
    let c = cat(q);
    let edge = max(smooth_edge(q, r, length(vec2(dpdx(q.x), dpdy(q.x)))), c.a);
    let shadow = around(q - vec2(0.0, r * 1.1 / look.form.z), r) * 0.26;
    let paper = mix(vec4(0.13, 0.09, 0.13, shadow), vec4(look.cut.rgb, 1.0), edge);
    return vec4(mix(paper.rgb, c.rgb, c.a), max(paper.a, c.a));
}
