// The name of the game is jelly too: a slow wave walks through the letters, the ears twitch, the spark twinkles, and letters give way under the pointer.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;
struct Logo { now: vec4<f32>, hand: vec4<f32> } // now: seconds, day; hand: where the pointer is (0..1), how strongly it presses
@group(1) @binding(0) var<uniform> look: Logo;
@group(1) @binding(1) var night: texture_2d<f32>;
@group(1) @binding(2) var samp: sampler;
@group(1) @binding(3) var bright: texture_2d<f32>;
const BASE: f32 = 0.760; // the line the letters stand on
const TALL: f32 = 0.350;
fn pulse(x: f32, w: f32) -> f32 { return exp(-x * x / (w * w)); }
@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    var p = in.uv; let t = look.now.x;
    let up = clamp((BASE - p.y) / TALL, -0.4, 1.9); // 0 at the feet of the letters, 1 at their heads
    // a push that travels from the N to the last letter, with a shiver behind it
    let front = fract(t / 6.5) * 1.9 - 0.25; let behind = front - p.x;
    let wave = select(0.0, sin(behind * 26.0) * exp(-behind * 5.5), behind > 0.0) * smoothstep(1.65, 1.2, front);
    let breath = 0.010 * sin(t * 1.5 + p.x * 7.0);
    let near = pulse((p.x - look.hand.x), 0.075) * look.hand.z * (0.85 + 0.15 * sin(t * 9.0));
    let tall = 1.0 + 0.085 * wave + breath - 0.16 * near; // how high the letters stand here
    p.y = BASE - (BASE - p.y) / tall;
    p.x += (0.0050 * wave + 0.0022 * sin(t * 1.1 + p.x * 5.0)) * max(up, 0.0) + (p.x - look.hand.x) * -0.10 * near;
    // ears: a quick double twitch now and then
    let ear = smoothstep(1.22, 1.55, up) * smoothstep(0.42, 0.48, p.x); let beat = fract(t / 5.2) * 5.2;
    let side = select(1.0, -1.0, p.x < 0.60); p.x += ear * side * 0.007 * (pulse(beat - 1.0, 0.07) + pulse(beat - 1.28, 0.07)); p.y += ear * 0.010 * (pulse(beat - 1.0, 0.07) + pulse(beat - 1.28, 0.07));
    // the spark grows and shrinks around its own middle
    let star = vec2(0.1868, 0.3293); let q = (p - star) * vec2(2.74, 1.0); let mine = smoothstep(0.082, 0.066, length(q));
    p = mix(p, star + (p - star) / (0.90 + 0.16 * sin(t * 2.1)), mine);
    let a = textureSample(night, samp, p); let b = textureSample(bright, samp, p);
    var c = mix(a, b, look.now.y);
    // a soft gleam slides over the letters behind the wave
    let gleam = pulse(p.x + (p.y - 0.5) * 0.16 - front + 0.05, 0.035); c = vec4(c.rgb + gleam * mix(0.16, 0.07, look.now.y) * step(0.5, c.a) * smoothstep(0.75, 1.0, c.a), c.a);
    return c;
}
