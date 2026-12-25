// Небо: переход цвета, сияние и диск солнца, звёзды.
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::{view, globals}};
import dusk_world::common::{Dusk, sky_color, hash3};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> dusk: Dusk;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position.xyz);
    var c = sky_color(dusk, d);
    let q = dot(d, dusk.sun.xyz);
    c *= 1.0 + dusk.b.z * smoothstep(cos(dusk.sun.w * 1.04), cos(dusk.sun.w * 0.96), q);
    // звёзды: по одной в части клеток направления
    let g = d * 95.0;
    let cell = floor(g);
    let h = hash3(cell);
    let at = 0.15 + 0.7 * hash3(cell + 71.0);
    let near = 1.0 - smoothstep(0.05, 0.10, length(fract(g) - at));
    let twinkle = 0.8 + 0.2 * sin(globals.time * (1.0 + h.z * 2.0) + h.y * 40.0);
    c += vec3(near * step(0.45, h.x) * h.y * 1.5 * twinkle * smoothstep(0.13, 0.30, d.y) * dusk.b.w);
    return vec4(c, 1.0);
}
