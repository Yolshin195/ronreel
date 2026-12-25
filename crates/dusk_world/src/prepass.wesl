// Глубина и тени: те же качания вершин, что в dusk.wesl.
import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, decompress_vertex},
    render::{mesh_functions, skinning, view_transformations::position_world_to_clip},
};
import bevy_render::globals::Globals;
import dusk_world::common::{Dusk, kind_of, sway};

// место времени в проходах глубины и теней
@group(0) @binding(1) var<uniform> globals: Globals;
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> dusk: Dusk;

@vertex
fn vertex(v0: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(v0, v0.instance_index);
@if(SKINNED)
    let m = skinning::skin_model(v.joint_indices, v.joint_weights, v0.instance_index);
@else
    let m = mesh_functions::get_world_from_local(v0.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(m, vec4(v.position, 1.0));
@if(VERTEX_COLORS)
    p = vec4(p.xyz + sway(p.xyz, kind_of(v.color.a), globals.time), 1.0);
    out.world_position = p;
    out.position = position_world_to_clip(p.xyz);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(NORMAL_PREPASS_OR_DEFERRED_PREPASS && VERTEX_NORMALS && SKINNED)
    out.world_normal = skinning::skin_normals(m, v.normal);
@if(NORMAL_PREPASS_OR_DEFERRED_PREPASS && VERTEX_NORMALS && !SKINNED)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, v0.instance_index);
@if(VERTEX_COLORS)
    out.color = v.color;
@if(MOTION_VECTOR_PREPASS)
    out.previous_world_position = p;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = v0.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(v0.instance_index, m[3]);
    return out;
}
