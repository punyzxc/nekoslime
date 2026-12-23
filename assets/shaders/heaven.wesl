// Where things are in the sky over the islands. The sky is measured in metres of a backdrop: x to the right, y up.
import bevy_pbr::render::mesh_view_bindings::view;
const FAR: f32 = 24.2;            // metres of the backdrop in one radian
const MIDDLE: vec2<f32> = vec2(18.6, 14.17); // the point straight ahead at the height of the eyes
const NOD: f32 = 0.85;            // the sky goes along when the player looks down, so the moon does not run away over the edge
// The way of the moon and of the sun, in turns from the highest point: both come up on the left and go down on the right.
fn on_arc(turn: f32) -> vec2<f32> { let a = turn * 6.28319; return vec2(15.2, 7.0) + vec2(sin(a) * 5.2, cos(a) * 6.5); }
fn nod() -> f32 { return (asin(clamp(view.world_from_view[2].y, -1.0, 1.0)) - 0.2094) * NOD; }
fn sky_point(way: vec3<f32>) -> vec2<f32> { return MIDDLE + FAR * vec2(atan2(way.x, -way.z), asin(clamp(way.y, -1.0, 1.0)) + nod()); }
fn sky_way(p: vec2<f32>) -> vec3<f32> { let a = (p - MIDDLE) / FAR - vec2(0.0, nod()); return vec3(sin(a.x) * cos(a.y), sin(a.y), -cos(a.x) * cos(a.y)); }
