// Один материал на весь мир: свет Bevy (солнце, тени, огни, небо) плюс
// дымка заставки. Вид поверхности — в альфе цвета вершины.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    skinning,
    mesh_view_bindings::{view, globals},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    view_transformations::position_world_to_clip,
};
@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;
import dusk_world::common::{Dusk, sky_color, haze, kind_of, sway, noise2};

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
    p = vec4(p.xyz + sway(p.xyz, kind_of(v.color.a), globals.time), 1.0);
    out.world_position = p;
    out.position = position_world_to_clip(p.xyz);
@if(SKINNED)
    out.world_normal = skinning::skin_normals(m, v.normal);
@else
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, v0.instance_index);
    // оттенок экземпляра едет в MeshTag
    let tag = mesh_functions::get_tag(v0.instance_index);
    let tint = select(f32(tag & 255u) / 128.0, 1.0, tag == 0u);
    out.color = vec4(v.color.rgb * tint, v.color.a);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = v0.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(v0.instance_index, m[3]);
    return out;
}

fn cloud(n: vec3<f32>) -> vec3<f32> {
    let k = dot(n, vec3(0.25, -0.80, -0.55)) * 0.5 + 0.5;
    var c = mix(vec3(0.296, 0.174, 0.347), vec3(0.445, 0.174, 0.323), clamp(k / 0.35, 0.0, 1.0));
    c = mix(c, vec3(0.730, 0.216, 0.246), clamp((k - 0.35) / 0.25, 0.0, 1.0));
    c = mix(c, vec3(1.0, 0.423, 0.216), clamp((k - 0.6) / 0.22, 0.0, 1.0));
    return mix(c, vec3(1.0, 0.672, 0.352), clamp((k - 0.82) / 0.18, 0.0, 1.0));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    let kind = kind_of(in.color.a);
    let p = in.world_position.xyz;
    let eye = view.world_position.xyz;
    let t = globals.time;
    var out: FragmentOutput;
    var c: vec3<f32>;
    var k = 1.0;

    if kind > 3.5 && kind < 4.5 {
        out.color = vec4(mix(cloud(normalize(in.world_normal)), sky_color(dusk, normalize(p - eye)), dusk.a.w), 1.0);
        return out;
    }
    if kind > 1.5 && kind < 2.5 {
        c = in.color.rgb * dusk.b.x;
    } else if kind > 8.5 {
        c = in.color.rgb * dusk.b.y / 0.7 * (0.92 + 0.08 * sin(t * 11.0 + p.x * 3.0 + p.z * 2.0));
    } else if kind > 2.5 && kind < 3.5 {
        // вода: небо в мелкой ряби
        let v = normalize(p - eye);
        let far = clamp(length(p - eye) / 900.0, 0.0, 1.0);
        let q = p.xz * 0.35;
        let w = vec2(noise2(q + vec2(t * 0.5, t * 0.2)) + 0.5 * noise2(q * 2.7 - vec2(t * 0.6, 0.0)), noise2(q + vec2(41.0 - t * 0.3, 17.0 + t * 0.4)) + 0.5 * noise2(q * 2.7 + vec2(9.0, t * 0.6))) - 0.75;
        let n = normalize(vec3(w.x, 1.0 / mix(0.10, 0.03, far), w.y));
        var r = reflect(v, n);
        r.y = abs(r.y);
        let sky = sky_color(dusk, normalize(r));
        // солнечная дорожка
        let glint = pow(max(dot(normalize(r), dusk.sun.xyz), 0.0), 900.0) * 6.0;
        c = sky * vec3<f32>(0.50, 0.50, 0.56) + in.color.rgb * 0.14 + dusk.halo1.rgb * glint;
        k = 0.55;
    } else {
        var pbr = pbr_input_from_standard_material(in, is_front);
        var base = in.color.rgb;
        if kind > 4.5 && kind < 5.5 {
            // асфальт: зерно, пятна и трещины; вдали остаётся ровный цвет
            let d = length(p - eye);
            let near = 1.0 - smoothstep(14.0, 55.0, d);
            let spots = noise2(p.xz * 0.55) * 0.6 + noise2(p.xz * 1.9 + 7.0) * 0.4;
            let grain = noise2(p.xz * 24.0);
            let crack = abs(noise2(p.xz * 0.9 + 3.0) + 0.35 * noise2(p.xz * 3.7) - 0.67);
            base *= 0.80 + 0.40 * spots;
            base *= mix(1.0, 0.84 + 0.32 * grain, near);
            base *= mix(1.0, 0.55, near * (1.0 - smoothstep(0.004, 0.016, crack)));
        }
        pbr.material.base_color = vec4(base, 1.0);
        pbr.material.diffuse_transmission = select(0.0, 0.45, kind > 5.5);
        // блик на матовом только вблизи: издали под низким солнцем он выбеливает луга
        pbr.material.reflectance = vec3<f32>(0.25 * (1.0 - smoothstep(15.0, 70.0, length(p - eye))));
        c = apply_pbr_lighting(pbr).rgb;
        if kind > 0.5 && kind < 1.5 {
            k = 0.8;
        }
    }
    let h = haze(dusk, p, eye, k);
    out.color = vec4(mix(c, h.rgb, h.w), 1.0);
    return out;
}
