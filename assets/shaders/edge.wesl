// The usual way of a point to the screen, with one difference. At the edge of a triangle the card asks for the place and the normal in the middle of a pixel,
// and that may lie outside of the triangle: such a point is lit wrongly, sparkles, and runs along the edge when the camera moves. Here everything is taken inside.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    view_transformations::position_world_to_clip,
};
struct Inside {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(perspective, centroid) world_position: vec4<f32>,
    @location(1) @interpolate(perspective, centroid) world_normal: vec3<f32>,
    @if(VERTEX_UVS_A)
    @location(2) @interpolate(perspective, centroid) uv: vec2<f32>,
    @if(VERTEX_COLORS)
    @location(5) @interpolate(perspective, centroid) color: vec4<f32>,
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    @location(6) @interpolate(flat) instance_index: u32,
}
@vertex
fn vertex(v: Vertex) -> Inside {
    let p = decompress_vertex(v, v.instance_index); var out: Inside;
    let world = mesh_functions::get_world_from_local(v.instance_index);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(p.normal, v.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(world, vec4<f32>(p.position, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    @if(VERTEX_UVS_A)
    out.uv = p.uv;
    @if(VERTEX_COLORS)
    out.color = p.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = v.instance_index;
    return out;
}
// The same in the form that the lighting of the engine understands.
fn whole(p: Inside) -> VertexOutput {
    var out: VertexOutput; out.position = p.position; out.world_position = p.world_position; out.world_normal = p.world_normal;
    @if(VERTEX_UVS_A)
    out.uv = p.uv;
    @if(VERTEX_COLORS)
    out.color = p.color;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = p.instance_index;
    return out;
}
