// Дым, искры, светлячки: каждая частица сама считает, где она сейчас.
// Масштаб сущности: x — ширина столба, y — высота. uv — фаза и случайность.
import bevy_pbr::render::{mesh_functions, mesh_view_bindings::{view, globals}, view_transformations::position_world_to_clip};
import dusk_world::common::{Dusk, haze};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> dusk: Dusk;
// 0 — дым, 1 — искры, 2 — светлячки
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> what: vec4<f32>;

struct In {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
}
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
}

@vertex
fn vertex(v: In) -> Out {
    let m = mesh_functions::get_world_from_local(v.instance_index);
    let base = m[3].xyz;
    let wide = length(m[0].xyz);
    let tall = length(m[1].xyz);
    let t = globals.time;
    let s = v.uv.y;
    var o: Out;
    var at: vec3<f32>;
    var r: f32;
    if what.x < 0.5 {
        let u = fract(v.uv.x + t * 0.33 / sqrt(tall));
        at = vec3(tall * (0.05 + 0.80 * pow(u, 1.5)) + wide * 0.45 * sin(u * 9.0 + s * 6.0), tall * (0.04 + 0.93 * u), -tall * 0.25 * u);
        r = wide * (0.34 + u * (0.8 + 0.35 * s));
        let a = 0.5 * pow(1.0 - u, 0.9) * min(1.0, u * 7.0);
        o.color = vec4(mix(vec3<f32>(1.0, 0.85, 0.8), vec3<f32>(0.694, 0.381, 0.352), 0.75) * 0.8, a);
    } else if what.x < 1.5 {
        let u = fract(v.uv.x + t * (0.22 + 0.2 * s));
        let z = fract(s * 57.0) * 2.0 - 1.0;
        let x = fract(s * 23.0) * 2.0 - 1.0;
        at = vec3(0.12 + u * 0.75 + x * 0.28 * (0.5 + u) + 0.10 * sin(t * 3.0 + s * 30.0), 0.65 + 2.6 * u, z * 0.25 + 0.08 * sin(t * 2.3 + s * 50.0)) * tall;
        r = 0.019 * (1.25 - u) * tall * smoothstep(0.0, 0.08, u) * (1.0 - smoothstep(0.85, 1.0, u));
        o.color = vec4(vec3<f32>(1.0, 0.323, 0.042) * 4.0, 1.0);
    } else {
        let z = fract(s * 57.0) * 2.0 - 1.0;
        let x = fract(s * 23.0) * 2.0 - 1.0;
        at = vec3(x * wide + sin(t * 0.4 + s * 40.0) * 0.6, (0.15 + 0.85 * v.uv.x) * tall + 0.25 * sin(t * 0.6 + s * 90.0), z * wide + cos(t * 0.35 + s * 70.0) * 0.6);
        let blink = smoothstep(0.1, 0.8, sin(t * (0.9 + s) + s * 60.0));
        r = 0.02 * blink;
        o.color = vec4(vec3<f32>(1.0, 0.62, 0.16) * 3.5, 1.0);
    }
    let p = base + at + v.position * r;
    o.world = p;
    o.normal = v.normal;
    o.position = position_world_to_clip(p);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if what.x > 0.5 {
        return in.color;
    }
    let v = normalize(view.world_position.xyz - in.world);
    let a = pow(abs(dot(normalize(in.normal), v)), 0.9) * in.color.a;
    let h = haze(dusk, in.world, view.world_position.xyz, 1.0);
    return vec4(mix(in.color.rgb, h.rgb, h.w), a);
}
