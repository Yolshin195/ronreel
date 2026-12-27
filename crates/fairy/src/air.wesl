// Воздух леса: лучи сквозь кроны, дымка между стволами, светлячки, дым труб.
// Каждая частица — четырёхугольник, повёрнутый к зрителю. position.xyz —
// середина, normal.xy — угол (−1..1), uv — фаза и случайность, uv_b — размер.
import bevy_pbr::render::{mesh_functions, mesh_view_bindings::{view, globals}, view_transformations::position_world_to_clip};
import fairy::common::{Air, fog, fog_color, noise2, fbm2};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> air: Air;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> what: vec4<f32>;

struct In {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) uv_b: vec2<f32>,
}
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) corner: vec2<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) fade: f32,
}

@vertex
fn vertex(v: In) -> Out {
    let m = mesh_functions::get_world_from_local(v.instance_index);
    let t = globals.time;
    let eye = view.world_position.xyz;
    var c = (m * vec4(v.position, 1.0)).xyz;
    var o: Out;
    o.corner = v.normal.xy;
    o.uv = v.uv;
    o.fade = 1.0;
    var p: vec3<f32>;
    if what.x < 0.5 {
        // луч: вытянут вдоль солнца, поворачивается вокруг своей оси
        let axis = normalize(air.sun.xyz);
        let side = normalize(cross(axis, eye - c) + vec3(1e-4, 0.0, 0.0));
        p = c + axis * v.normal.y * v.uv_b.y + side * v.normal.x * v.uv_b.x;
        o.fade = 0.65 + 0.35 * sin(t * (0.10 + 0.1 * v.uv.y) + v.uv.y * 40.0);
    } else {
        var size = v.uv_b;
        if what.x < 1.5 {
            c += vec3(sin(t * 0.05 + v.uv.y * 40.0) * 2.0, 0.0, cos(t * 0.04 + v.uv.y * 23.0) * 1.5);
        } else if what.x < 2.5 {
            let s = v.uv.y;
            c += vec3(sin(t * 0.4 + s * 40.0), 0.6 * sin(t * 0.5 + s * 90.0), cos(t * 0.35 + s * 70.0)) * 0.7;
            o.fade = smoothstep(0.0, 0.7, sin(t * (0.8 + s) + s * 60.0) * 0.5 + 0.35 + v.uv.x);
        } else {
            // дым поднимается и расползается
            let u = fract(v.uv.x + t * 0.055);
            c += vec3(u * u * 1.5 + 0.30 * sin(u * 7.0 + v.uv.y * 6.0), 0.2 + u * 5.0, -0.6 * u * u + 0.2 * cos(u * 6.0 + v.uv.y * 9.0)) * v.uv_b.y;
            size = v.uv_b.xx * (0.45 + 1.9 * u);
            o.fade = pow(1.0 - u, 1.2) * min(1.0, u * 9.0);
        }
        let right = normalize(view.world_from_view[0].xyz);
        var up = normalize(view.world_from_view[1].xyz);
        if what.x < 1.5 {
            up = vec3(0.0, 1.0, 0.0);
        }
        p = c + right * v.normal.x * size.x + up * v.normal.y * size.y;
    }
    o.world = p;
    o.position = position_world_to_clip(p);
    return o;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let eye = view.world_position.xyz;
    let d = in.world - eye;
    let dist = length(d);
    let k = air.sun.w;
    let r = length(in.corner);
    if what.x < 0.5 {
        let streak = 0.45 + 0.55 * noise2(vec2(in.corner.x * 5.0 + in.uv.y * 50.0, globals.time * 0.07));
        let across = pow(max(1.0 - in.corner.x * in.corner.x, 0.0), 2.0);
        let ends = smoothstep(-1.0, -0.25, in.corner.y) * smoothstep(1.0, 0.45, in.corner.y);
        // смотришь к солнцу — луч ярче
        let q = pow(max(dot(d / dist, normalize(air.sun.xyz)), 0.0), 2.0);
        let a = across * ends * streak * in.fade * (0.25 + 0.75 * q) * smoothstep(1.5, 9.0, dist) * what.y * k;
        return vec4(air.fog2.rgb * a, 0.0);
    }
    if what.x < 1.5 {
        let n = fbm2(in.corner * vec2(2.2, 1.6) + in.uv.y * 30.0 + globals.time * 0.012);
        let a = smoothstep(1.0, 0.1, r) * smoothstep(0.25, 0.75, n + 0.12) * smoothstep(-1.0, -0.45, in.corner.y) * smoothstep(5.0, 16.0, dist) * what.y * k;
        return vec4(fog_color(air, d / dist) * 1.1, a);
    }
    if what.x < 2.5 {
        let a = pow(max(1.0 - r, 0.0), 2.2) * in.fade * k;
        return vec4(vec3(1.0, 0.72, 0.24) * a * 3.0, 0.0);
    }
    let n = fbm2(in.corner * 1.5 + in.uv.y * 30.0 + in.uv.x * 9.0);
    let a = smoothstep(1.0, 0.15, r) * smoothstep(0.2, 0.75, n + 0.25 * (1.0 - r)) * in.fade * 0.62;
    let lit = 0.55 + 0.45 * clamp(dot(normalize(vec3(in.corner.x, in.corner.y, 0.4)), vec3(0.6, 0.7, 0.3)), 0.0, 1.0);
    let c = mix(vec3(0.55, 0.42, 0.42), mix(vec3(0.42, 0.44, 0.40), vec3(1.0, 0.90, 0.70), lit), k) * lit;
    let f = fog(air, in.world, eye);
    return vec4(mix(c, f.rgb, f.w), a);
}
