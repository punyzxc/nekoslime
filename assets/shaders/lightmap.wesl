// Soft coloured light under the cats, baked every frame into a small map: left to the surfaces to read.
import bevy_pbr::render::forward_io::VertexOutput;
import super::field::{receive, behind_wall, ground};
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let lower = in.uv.y >= 0.5; let v = fract(in.uv.y * 2.0);
    let xz = vec2(-7.0 + 14.0 * in.uv.x, -5.2 + 10.0 * v); let p = vec3(xz.x, ground(xz), xz.y); let r = receive(p);
    return select(vec4(r.light, behind_wall(p)), vec4(r.bleed, r.ao), lower);
}
